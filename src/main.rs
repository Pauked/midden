mod menu;
mod quick_look;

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
use midden::log;
use midden::settings::Store;
use midden::volumes;

use objc2_foundation::{NSFileManager, NSString, NSURL};

use menu::Menus;

/// See what is filling a disk, as one picture.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// The folder or disk to look at, instead of picking one in the window. It
    /// is only read. Nothing is moved to the Trash without asking.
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
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "midden started");
    if let Some(folder) = &args.folder {
        app.open(folder);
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
    let log = home.join("Library/Logs/midden/midden.log");
    // Worth knowing, but no reason not to start.
    let log = match log::start(&log) {
        Ok(()) => Some(log),
        Err(error) => {
            eprintln!("can't write {}: {error}", log.display());
            None
        }
    };
    Ok(Mac {
        log,
        store: Store::new(settings),
        scans: Cache::new(home.join("Library/Caches/midden")),
        home,
        disk: &MacDisk,
        drives: volumes::drives,
        reveal,
        open,
        choose_app: || {
            let apps = rfd::FileDialog::new().add_filter("Apps", &["app"]);
            apps.set_directory("/Applications").pick_file()
        },
        quick_look: quick_look::show,
        trash,
        choose_folder: || rfd::FileDialog::new().pick_folder(),
    })
}

fn demo_mac() -> Result<Mac> {
    let folder = env::temp_dir().join("midden-demo");
    demo::empty(&folder).context("can't set up the demo")?;
    Ok(demo::mac(&folder)?)
}

/// Asks macOS, which knows the right Trash for each drive.
fn trash(path: &Path) -> io::Result<()> {
    let path = path
        .to_str()
        .ok_or_else(|| io::Error::other("its name can't be read"))?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| io::Error::other(error.localizedDescription().to_string()))
}

fn reveal(path: &Path) -> io::Result<()> {
    run_open(Command::new("/usr/bin/open").arg("-R").arg(path))
}

fn open(path: &Path, app: Option<&Path>) -> io::Result<()> {
    let mut command = Command::new("/usr/bin/open");
    if let Some(app) = app {
        command.arg("-a").arg(app);
    }
    run_open(command.arg(path))
}

fn run_open(command: &mut Command) -> io::Result<()> {
    let output = command.output()?;
    if output.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&output.stderr);
    let why = why.lines().next().unwrap_or("macOS refused");
    Err(io::Error::other(why.to_owned()))
}
