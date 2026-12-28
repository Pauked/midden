//! A short film of midden for showing people: a disk being scanned, then a look
//! inside it. Writes `<dir>/frames/NNNNN.png`, 30 a second, the same every run.
//!
//! cargo run --release --example reel -- --config <demo.toml> --out-dir <dir>
//!
//! The config must say `environment = "demo"`, so that nothing real is drawn.

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, anyhow, ensure};
use clap::Parser;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::config::{Config, Environment};
use midden::demo::{self, DemoDisk};
use midden::disk::{Disk, Space};
use midden::scan::ScanError;
use midden::tree::{SharedTree, Tree};

/// Drawn at twice this in pixels.
const SIZE: eframe::egui::Vec2 = vec2(960.0, 600.0);
const FPS: f32 = 30.0;
/// How long the scan takes on film.
const SCAN_FRAMES: usize = 210;

#[derive(Parser)]
struct Args {
    #[arg(long)]
    config: PathBuf,
    #[arg(long)]
    out_dir: PathBuf,
}

/// The demo's disks, scanned in step with the film and not the clock.
struct FilmDisk {
    /// Folders the scan may have read by now, and how many it has.
    allowed: AtomicUsize,
    read: AtomicUsize,
}

static DISK: FilmDisk = FilmDisk {
    allowed: AtomicUsize::new(0),
    read: AtomicUsize::new(0),
};

impl Disk for FilmDisk {
    fn find(&self, path: &Path) -> Result<PathBuf, String> {
        DemoDisk.find(path)
    }

    fn is_folder(&self, path: &Path) -> Option<bool> {
        DemoDisk.is_folder(path)
    }

    fn folders_in(&self, folder: &Path) -> Vec<String> {
        DemoDisk.folders_in(folder)
    }

    fn name(&self, path: &Path) -> String {
        DemoDisk.name(path)
    }

    fn scan(&self, root: &Path, tree: &SharedTree) -> Result<Vec<PathBuf>, ScanError> {
        let whole = SharedTree::new(Tree::new(root));
        DemoDisk.scan(root, &whole)?;
        let whole = whole.lock();
        let mut waiting = VecDeque::from([(whole.root(), tree.lock().top())]);
        while let Some((from, to)) = waiting.pop_front() {
            while self.read.load(Ordering::Acquire) >= self.allowed.load(Ordering::Acquire) {
                thread::sleep(Duration::from_micros(200));
            }
            let mut tree = tree.lock();
            for &node in whole.children(from) {
                if whole.is_folder(node) {
                    waiting.push_back((node, tree.add_folder(to, whole.name(node))));
                } else {
                    tree.copy_file(to, &whole, node);
                }
            }
            drop(tree);
            self.read.fetch_add(1, Ordering::Release);
        }
        tree.lock().sort();
        Ok(Vec::new())
    }

    fn is_same_drive(&self, root: &Path, folder: &Path) -> bool {
        DemoDisk.is_same_drive(root, folder)
    }

    fn space(&self, root: &Path) -> Option<Space> {
        DemoDisk.space(root)
    }

    fn items(&self, root: &Path) -> Option<u64> {
        DemoDisk.items(root)
    }

    fn apps_for(&self, file: &Path) -> Vec<PathBuf> {
        DemoDisk.apps_for(file)
    }

    fn now(&self) -> SystemTime {
        DemoDisk.now()
    }
}

struct Film {
    window: Harness<'static, App>,
    folder: PathBuf,
    frames: usize,
    pointer: Pos2,
}

fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(
        Config::load(&args.config)?.environment == Environment::Demo,
        "reel only runs with environment = \"demo\" in the --config file"
    );
    let folder = args.out_dir.join("frames");
    fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    let settings = tempfile::tempdir()?;
    let app = App::new(Mac {
        disk: &DISK,
        // No saved scan, so that it has to make one.
        scans: Cache::default(),
        ..demo::mac(settings.path())?
    });
    let window = Harness::builder()
        .with_size(SIZE)
        .with_pixels_per_point(2.0)
        .with_step_dt(1.0 / FPS)
        .wgpu()
        .build_eframe(|_| app);
    let mut film = Film {
        window,
        folder,
        frames: 0,
        pointer: pos2(620.0, 420.0),
    };
    film.play()?;
    println!("{} frames", film.frames);
    Ok(())
}

impl Film {
    fn play(&mut self) -> Result<()> {
        self.hold(20)?;
        self.click("Macintosh HD", 1)?;
        self.scan()?;
        self.hold(50)?;
        for folder in ["Users, ", "alex, ", "Developer, "] {
            self.click(folder, 2)?;
            self.hold(32)?;
        }
        self.click("Macintosh HD", 1)?;
        self.hold(45)
    }

    /// Lets the scan read a few more folders before each frame.
    fn scan(&mut self) -> Result<()> {
        let whole = SharedTree::new(Tree::new("/"));
        DemoDisk.scan(Path::new("/"), &whole)?;
        let folders = whole.lock().folders().count() + 1;
        for frame in 1..=SCAN_FRAMES {
            let allowed = folders * frame / SCAN_FRAMES;
            DISK.allowed.store(allowed, Ordering::Release);
            while DISK.read.load(Ordering::Acquire) < allowed {
                thread::sleep(Duration::from_micros(200));
            }
            if frame == SCAN_FRAMES {
                // Time to tidy up and end, so that the next frame sees it done.
                thread::sleep(Duration::from_millis(300));
            }
            self.shoot()?;
        }
        Ok(())
    }

    fn hold(&mut self, frames: usize) -> Result<()> {
        (0..frames).try_for_each(|_| self.shoot())
    }

    /// Moves the pointer to something, slowing as it arrives, and clicks it.
    fn click(&mut self, label: &str, times: usize) -> Result<()> {
        const MOVE_FRAMES: usize = 18;
        let place = self.window.get_by_label_contains(label).rect();
        let target = pos2(
            place.left() + place.width().min(120.0) / 2.0,
            place.center().y,
        );
        let start = self.pointer;
        for frame in 1..=MOVE_FRAMES {
            let left = 1.0 - frame as f32 / MOVE_FRAMES as f32;
            self.pointer = target + (start - target) * left.powi(3);
            self.window.event(Event::PointerMoved(self.pointer));
            self.shoot()?;
        }
        for _ in 0..times {
            for pressed in [true, false] {
                self.window.event(Event::PointerButton {
                    pos: self.pointer,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
                self.shoot()?;
            }
        }
        Ok(())
    }

    fn shoot(&mut self) -> Result<()> {
        self.window.step();
        self.frames += 1;
        let file = self.folder.join(format!("{:05}.png", self.frames));
        let picture = self.window.render().map_err(|error| anyhow!(error))?;
        picture
            .save(&file)
            .with_context(|| format!("writing {}", file.display()))
    }
}
