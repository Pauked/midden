use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use clap::{Parser, Subcommand};
use eframe::egui;
use midden::app::{App, Mac};
use midden::config::{Config, Environment};
use midden::demo;
use midden::system::{Menus, name_of_trash, remember_window_place, start_log, this_mac};
use midden::{scan, scan_mode, words};

/// See what is filling a disk, as one picture.
#[derive(Parser)]
#[command(
    version,
    args_conflicts_with_subcommands = true,
    disable_help_subcommand = true
)]
struct Args {
    #[command(subcommand)]
    task: Option<Task>,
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

/// What midden does without a window.
#[derive(Subcommand)]
enum Task {
    /// Scan a folder or drive and save a record of it, with no window.
    ///
    /// The file has the name, size and date of everything in the folder. If the
    /// scan fails, any file already there is left as it was.
    Scan {
        /// The folder or drive to scan. It is only read.
        folder: PathBuf,
        /// The file to save to. It can replace only a scan of the same folder,
        /// and the folder it goes in must be there.
        #[arg(long, value_name = "FILE")]
        to: PathBuf,
        /// Name each file and folder that couldn't be read, not only how many.
        #[arg(long)]
        list_unreadable: bool,
    },
}

fn main() -> Result<()> {
    let args = Args::parse();
    if let Some(Task::Scan {
        folder,
        to,
        list_unreadable,
    }) = &args.task
    {
        return scan_to_file(folder, to, *list_unreadable);
    }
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

fn scan_to_file(folder: &Path, to: &Path, list_unreadable: bool) -> Result<()> {
    let home = env::home_dir().context("can't find your home folder")?;
    // It has already said so if there can't be one.
    let _ = start_log(&home);
    let report = scan_mode::run(folder, to, scan::scan)
        .inspect_err(|problem| tracing::warn!("nothing was saved: {problem}"))?;
    let mut out = io::stdout().lock();
    writeln!(out, "{report}")?;
    if list_unreadable && !report.unreadable.is_empty() {
        writeln!(out, "\nCouldn't be read:")?;
        for path in &report.unreadable {
            writeln!(out, "{}", path.display())?;
        }
    }
    if report.is_limited {
        eprintln!(
            "Warning: midden doesn't have Full Disk Access here, so macOS may have hidden some \
             files. Turn it on for midden in System Settings > Privacy & Security. From a \
             terminal, it is the terminal's access that counts."
        );
    }
    Ok(())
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
