mod menu;

use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow};
use clap::Parser;
use eframe::egui;
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::config::{Config, Environment};
use midden::demo;
use midden::disk::MacDisk;
use midden::settings::Store;
use midden::volumes;

use menu::Menus;

/// See what is filling a disk, as one picture.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// The folder or disk to look at, instead of picking one in the window. It
    /// is only read, never changed.
    folder: Option<PathBuf>,
    /// A settings file, needed only for the demo (see the README).
    #[arg(long)]
    config: Option<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let config = match &args.config {
        Some(path) => Config::load(path)?,
        None => Config::default(),
    };
    let mut app = App::new(match config.environment {
        Environment::Prod => this_mac()?,
        Environment::Demo => demo_mac()?,
    });
    if let Some(folder) = &args.folder {
        app.open(folder);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("midden")
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([400.0, 300.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "midden",
        options,
        Box::new(|creation| {
            let menus = Menus::new(&creation.egui_ctx)?;
            Ok(Box::new(Midden { app, menus }))
        }),
    )
    .map_err(|error| anyhow!("{error}"))
}

/// The app and its menus.
struct Midden {
    app: App,
    menus: Menus,
}

impl eframe::App for Midden {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.menus.ask(&mut self.app);
        self.app.draw(ui);
        self.menus.update(&self.app);
    }
}

fn this_mac() -> Result<Mac> {
    let home = env::home_dir().context("can't find your home folder")?;
    let settings = home.join("Library/Application Support/midden/settings.toml");
    Ok(Mac {
        store: Store::new(settings),
        scans: Cache::new(home.join("Library/Caches/midden")),
        home,
        disk: &MacDisk,
        drives: volumes::drives,
        reveal,
        choose_folder: || rfd::FileDialog::new().pick_folder(),
    })
}

fn demo_mac() -> Result<Mac> {
    let folder = env::temp_dir().join("midden-demo");
    demo::empty(&folder).context("can't set up the demo")?;
    Ok(demo::mac(&folder)?)
}

fn reveal(path: &Path) -> io::Result<()> {
    let status = Command::new("/usr/bin/open").arg("-R").arg(path).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("the Finder refused"))
    }
}
