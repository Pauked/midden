//! Quick Look, in a window of its own from macOS's `qlmanage`. The panel the
//! Finder uses can't be shown without `unsafe` code.

use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};

/// The last one shown, which may have been closed since.
static SHOWN: Mutex<Option<Child>> = Mutex::new(None);

/// Shows one at a time: the last closes when the next is asked for.
pub fn show(path: &Path) -> io::Result<()> {
    let next = Command::new("/usr/bin/qlmanage")
        .arg("-p")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let last = SHOWN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(next);
    if let Some(mut last) = last {
        // No harm if it has already gone. It has to be waited for either way,
        // or macOS keeps a note of it until midden quits.
        last.kill()?;
        last.wait()?;
    }
    Ok(())
}
