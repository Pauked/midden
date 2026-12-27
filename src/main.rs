use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use clap::Parser;
use eframe::egui;
use midden::app::App;

/// See what is filling a disk, as one picture.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// The folder or disk to look at. It is only read, never changed.
    folder: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let root = args
        .folder
        .canonicalize()
        .with_context(|| format!("can't open {}", args.folder.display()))?;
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
        Box::new(|_| Ok(Box::new(App::new(root)))),
    )
    .map_err(|error| anyhow!("{error}"))
}
