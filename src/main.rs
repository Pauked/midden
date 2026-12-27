use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow};
use clap::Parser;
use eframe::egui;
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::settings::Store;
use midden::volumes;

/// See what is filling a disk, as one picture.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// The folder or disk to look at, instead of picking one in the window. It
    /// is only read, never changed.
    folder: Option<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let home = env::home_dir().context("can't find your home folder")?;
    let settings = home.join("Library/Application Support/midden/settings.toml");
    let mut app = App::new(Mac {
        store: Store::new(settings),
        scans: Cache::new(home.join("Library/Caches/midden")),
        home,
        drives: volumes::drives,
        reveal,
        choose_folder: || rfd::FileDialog::new().pick_folder(),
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
    eframe::run_native("midden", options, Box::new(|_| Ok(Box::new(app))))
        .map_err(|error| anyhow!("{error}"))
}

fn reveal(path: &Path) -> io::Result<()> {
    let status = Command::new("/usr/bin/open").arg("-R").arg(path).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("the Finder refused"))
    }
}
