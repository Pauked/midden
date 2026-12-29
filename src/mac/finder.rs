//! What the Finder does for midden.

use std::io;
use std::path::Path;
use std::process::Command;

use objc2_foundation::{NSFileManager, NSString, NSURL};

/// Asks macOS, which knows the right Trash for each drive.
pub fn trash(path: &Path) -> io::Result<()> {
    let path = path
        .to_str()
        .ok_or_else(|| io::Error::other("its name can't be read"))?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| io::Error::other(error.localizedDescription().to_string()))
}

pub fn reveal(path: &Path) -> io::Result<()> {
    run_open(Command::new("/usr/bin/open").arg("-R").arg(path))
}

pub fn open(path: &Path, app: Option<&Path>) -> io::Result<()> {
    let mut command = Command::new("/usr/bin/open");
    if let Some(app) = app {
        command.arg("-a").arg(app);
    }
    run_open(command.arg(path))
}

/// Opens a web page in the usual browser.
pub fn visit(page: &str) -> io::Result<()> {
    run_open(Command::new("/usr/bin/open").arg(page))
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
