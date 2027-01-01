//! midden's screens, for showing people, drawn off-screen from the demo and
//! written as `<dir>/<shot>/midden.png`. The same pictures every run.
//!
//! cargo run --release --example screens -- --config <demo.toml> --out-dir <dir>
//!
//! The config must say `environment = "demo"`, so that nothing real is drawn.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, ensure};
use clap::Parser;
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::App;
use midden::config::{Config, Environment};
use midden::demo;
use midden::keys::Command;

#[derive(Parser)]
struct Args {
    #[arg(long)]
    config: PathBuf,
    #[arg(long)]
    out_dir: PathBuf,
}

type Window = Harness<'static, App>;

/// What to do before a picture, starting from the start screen.
type Prepare = fn(&mut Window);

const SHOTS: [(&str, Prepare); 15] = [
    ("start", |_| {}),
    ("about", |window| {
        open_afresh(window);
        window.state_mut().ask(Command::About);
    }),
    ("map", |window| {
        open_afresh(window);
    }),
    ("saved-scan", |window| open(window, "/")),
    ("scanning", |window| {
        window.state_mut().open(Path::new("/Volumes/Photos"));
        for _ in 0..100 {
            thread::sleep(Duration::from_millis(10));
            window.step();
        }
    }),
    ("scan-history", |window| {
        open(window, "/");
        let keys = Modifiers::COMMAND | Modifiers::SHIFT;
        press(window, keys, Key::Y);
    }),
    ("kinds", |window| {
        open_afresh(window);
        press(window, Modifiers::COMMAND, Key::J);
        press(window, Modifiers::COMMAND, Key::J);
    }),
    ("biggest", |window| {
        open_afresh(window);
        press(window, Modifiers::COMMAND, Key::B);
    }),
    ("changes", |window| {
        open_afresh(window);
        window.get_by_label("Changes").click_accesskit();
        window.run_steps(3);
    }),
    ("find", |window| {
        open_afresh(window);
        press(window, Modifiers::COMMAND, Key::F);
        window
            .get_by_role(eframe::egui::accesskit::Role::TextInput)
            .type_text(".mkv .mov");
        window.run_steps(3);
        wait(window);
    }),
    ("trash", |window| {
        open_afresh(window);
        open(window, "/Users/alex/Developer/lantern");
        press(window, Modifiers::NONE, Key::ArrowDown);
        press(window, Modifiers::COMMAND, Key::Backspace);
    }),
    ("folder", |window| {
        open_afresh(window);
        open(window, "/Users/alex/Developer");
        press(window, Modifiers::NONE, Key::ArrowDown);
    }),
    ("details", |window| {
        window.state_mut().ask(Command::Settings);
        window.run_steps(6);
        for name in ["Details above the list", "Close"] {
            window.get_by_label(name).click_accesskit();
            window.run_steps(3);
        }
        open_afresh(window);
        press(window, Modifiers::NONE, Key::ArrowDown);
    }),
    ("folder-again", |window| {
        open_afresh(window);
        for again in [false, true] {
            window
                .get_by_label_contains("Applications, ")
                .click_secondary();
            window.run_steps(3);
            if !again {
                window
                    .get_by_label("Scan This Folder Again")
                    .click_accesskit();
                window.run_steps(3);
                wait(window);
            }
        }
    }),
    ("go-to-folder", |window| {
        open_afresh(window);
        press(window, Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
        window
            .get_by_role(eframe::egui::accesskit::Role::TextInput)
            .type_text("target");
        for _ in 0..20 {
            thread::sleep(Duration::from_millis(10));
            window.step();
        }
    }),
];

fn main() -> Result<()> {
    let args = Args::parse();
    let config = Config::load(&args.config)?;
    ensure!(
        config.environment == Environment::Demo,
        "screens only runs with environment = \"demo\" in the --config file"
    );
    for (name, prepare) in SHOTS {
        // The file name is what a frame drawn round the picture would show.
        let folder = args.out_dir.join(name);
        fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
        let file = folder.join("midden.png");
        draw(prepare)?
            .save(&file)
            .with_context(|| format!("writing {}", file.display()))?;
        println!("{}", file.display());
    }
    Ok(())
}

fn draw(prepare: Prepare) -> Result<image::RgbaImage> {
    let folder = tempfile::tempdir()?;
    let app = App::new(demo::mac(folder.path())?);
    let mut window = Harness::builder()
        .with_size(vec2(1100.0, 700.0))
        .with_pixels_per_point(2.0)
        .with_step_dt(0.02)
        .wgpu()
        .build_eframe(|_| app);
    window.run_steps(3);
    prepare(&mut window);
    window.run_steps(3);
    window.render().map_err(|error| anyhow!(error))
}

fn open(window: &mut Window, path: &str) {
    window.state_mut().open(Path::new(path));
    wait(window);
}

/// The main disk without the banner of a saved scan.
fn open_afresh(window: &mut Window) {
    open(window, "/");
    press(window, Modifiers::COMMAND, Key::R);
    wait(window);
}

fn wait(window: &mut Window) {
    while window.state().is_busy() {
        thread::sleep(Duration::from_millis(5));
        window.step();
    }
    window.run_steps(3);
}

fn press(window: &mut Window, modifiers: Modifiers, key: Key) {
    window.key_press_modifiers(modifiers, key);
    window.run_steps(3);
}
