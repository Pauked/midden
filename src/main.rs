use std::env;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, anyhow};
use clap::{Parser, Subcommand};
use eframe::egui;
use midden::app::{App, Mac};
use midden::compare_mode::{self, Request};
use midden::config::{Config, Environment};
use midden::demo;
use midden::system::{
    Menus, name_of_trash, quick_look, remember_window_place, start_log, this_mac,
};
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
    /// List what is in only one of a saved scan and a backup, or another size.
    ///
    /// The drive that was scanned doesn't have to exist any more. The names of
    /// the two top folders don't matter, nor do capitals or how accents are
    /// written. Exits with 0 if everything in the first is in the second, 1 if
    /// not or if midden can't tell, and 2 if something went wrong.
    Compare {
        /// A file from `midden scan`, or one saved by midden's window.
        #[arg(value_name = "SCAN")]
        before: PathBuf,
        /// Another scan, or a folder to scan now. It is only read.
        #[arg(value_name = "SCAN OR FOLDER")]
        after: PathBuf,
        /// Compare only this folder of the first, such as `Dropbox`.
        #[arg(long = "from", value_name = "FOLDER")]
        before_folder: Option<PathBuf>,
        /// Look for it in this folder of the second, such as `Dropbox-Mirror`.
        #[arg(long = "in", value_name = "FOLDER")]
        after_folder: Option<PathBuf>,
        /// List every file, not only the folders they are in.
        #[arg(long)]
        files: bool,
        /// Save the list to a new file that only you can read, and print only the
        /// totals.
        #[arg(long, value_name = "FILE")]
        to: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let args = Args::parse();
    let is_comparing = matches!(args.task, Some(Task::Compare { .. }));
    match run(args) {
        Ok(code) => code,
        Err(error) => {
            // Whoever was reading has seen enough, as `head` has.
            let is_unread = error.chain().any(|cause| {
                let cause = cause.downcast_ref::<io::Error>();
                cause.is_some_and(|cause| cause.kind() == io::ErrorKind::BrokenPipe)
            });
            if !is_unread {
                eprintln!("Error: {error}");
            }
            // As with `diff`, 1 is for having found something.
            ExitCode::from(if is_comparing { 2 } else { 1 })
        }
    }
}

fn run(args: Args) -> Result<ExitCode> {
    match args.task {
        Some(Task::Scan {
            folder,
            to,
            list_unreadable,
        }) => scan_to_file(&folder, &to, list_unreadable).map(|()| ExitCode::SUCCESS),
        Some(Task::Compare {
            before,
            after,
            before_folder,
            after_folder,
            files,
            to,
        }) => compare(&Request {
            before,
            after,
            before_folder,
            after_folder,
            every_file: files,
            to,
        }),
        None => open_window(&args).map(|()| ExitCode::SUCCESS),
    }
}

fn open_window(args: &Args) -> Result<()> {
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

fn compare(request: &Request) -> Result<ExitCode> {
    let home = env::home_dir().context("can't find your home folder")?;
    let _ = start_log(&home);
    let mut out = BufWriter::new(io::stdout().lock());
    let is_all_there = compare_mode::run(request, &mut out)?;
    out.flush()?;
    Ok(ExitCode::from(u8::from(!is_all_there)))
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

    fn on_exit(&mut self) {
        quick_look::close();
    }
}

fn demo_mac() -> Result<Mac> {
    let folder = env::temp_dir().join("midden-demo");
    demo::empty(&folder).context("can't set up the demo")?;
    Ok(demo::mac(&folder)?)
}
