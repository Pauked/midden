//! Writes the app's icon in every size that `iconutil -c icns` expects in a
//! `.iconset` folder.
//!
//! cargo run --release --example icon -- <dir>

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use image::RgbaImage;
use midden::app_icon;

/// Each at 1x and 2x.
const SIZES: [u32; 5] = [16, 32, 128, 256, 512];

fn main() -> Result<()> {
    let folder = std::env::args_os().nth(1).map(PathBuf::from);
    let folder = folder.context("usage: icon <dir>")?;
    fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    for size in SIZES {
        draw(size)?.save(folder.join(format!("icon_{size}x{size}.png")))?;
        draw(size * 2)?.save(folder.join(format!("icon_{size}x{size}@2x.png")))?;
    }
    Ok(())
}

fn draw(size: u32) -> Result<RgbaImage> {
    RgbaImage::from_raw(size, size, app_icon::draw(size)).context("the icon is the wrong size")
}
