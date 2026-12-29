use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use clap::Parser;
use eframe::egui;
use midden::app::{App, Mac};
use midden::config::{Config, Environment};
use midden::demo;
use midden::system::{Menus, name_of_trash, remember_window_place, this_mac};
use midden::words;

/// See what is filling a disk, as one picture.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// The folder or disk to look at, instead of picking one in the window. It
    /// is only read. Nothing is moved to the Trash without asking.
    folder: Option<PathBuf>,
    /// Scan the folder again, even if there is a saved scan of it. The new scan
    /// is saved in its place.
    #[arg(long, requires = "folder")]
    fresh: bool,
    /// A settings file, needed only for the demo (see `docs/development.md`).
    #[arg(long)]
    config: Option<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let config = match &args.config {
        Some(path) => Config::load(path)?,
        None => Config::default(),
    };
    let is_real = config.environment == Environment::Prod;
    let mut app = App::new(match config.environment {
        Environment::Prod => this_mac().context("can't find your home folder")?,
        Environment::Demo => demo_mac()?,
    });
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "midden started");
    match &args.folder {
        Some(folder) if args.fresh => app.open_afresh(folder),
        Some(folder) => app.open(folder),
        None => {}
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("midden")
            // Nothing, or eframe puts its own in the Dock in place of the app's.
            .with_icon(egui::IconData::default())
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([400.0, 300.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "midden",
        options,
        Box::new(|creation| {
            if is_real {
                words::call_the_trash(name_of_trash());
            }
            let menus = Menus::new(&creation.egui_ctx)?;
            // The demo's is always the same, for its pictures.
            if is_real {
                remember_window_place();
            }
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

fn demo_mac() -> Result<Mac> {
    let folder = env::temp_dir().join("midden-demo");
    demo::empty(&folder).context("can't set up the demo")?;
    Ok(demo::mac(&folder)?)
}
