//! Quick Look, in a window of its own from macOS's `qlmanage`. The panel the
//! Finder uses can't be shown without `unsafe` code.

use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;

static SHOWN: Preview = Preview::none();

/// Shows one at a time: the last closes when the next is asked for.
pub fn show(path: &Path) -> io::Result<()> {
    let mut next = Command::new("/usr/bin/qlmanage");
    next.arg("-p").arg(path);
    SHOWN.replace(&mut next)
}

/// Closes the one on show, if there is one. It would outlive midden otherwise.
pub fn close() {
    SHOWN.close();
}

/// The last one shown, which may have been closed since.
struct Preview(Mutex<Option<Child>>);

impl Preview {
    const fn none() -> Self {
        Self(Mutex::new(None))
    }

    fn replace(&self, next: &mut Command) -> io::Result<()> {
        let next = next
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        self.put(Some(next));
        Ok(())
    }

    fn close(&self) {
        self.put(None);
    }

    /// Ends the last one. Never waits for it here: one that is reading a slow
    /// drive only goes once the drive answers, and the window would freeze.
    fn put(&self, next: Option<Child>) {
        let last = {
            let mut shown = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::replace(&mut *shown, next)
        };
        let Some(mut last) = last else { return };
        // No harm if it has already gone.
        if let Err(error) = last.kill() {
            tracing::warn!("can't close Quick Look: {error}");
        }
        // It has to be waited for, or macOS keeps a note of it until midden quits.
        thread::spawn(move || last.wait());
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::process::Command;
    use std::thread;
    use std::time::{Duration, Instant};

    use super::Preview;

    /// Something that stays until it is ended, and its number.
    fn show(preview: &Preview) -> io::Result<u32> {
        preview.replace(Command::new("/bin/sleep").arg("60"))?;
        let shown = preview.0.lock().map_err(|_| io::Error::other("poisoned"))?;
        shown
            .as_ref()
            .map(std::process::Child::id)
            .ok_or(io::Error::other("none"))
    }

    fn is_running(id: u32) -> io::Result<bool> {
        let id = id.to_string();
        Ok(Command::new("/bin/ps")
            .args(["-p", &id])
            .output()?
            .status
            .success())
    }

    /// Whether it has gone, and nothing is left of it, before long.
    fn goes(id: u32) -> io::Result<bool> {
        let start = Instant::now();
        while is_running(id)? {
            if start.elapsed() > Duration::from_secs(10) {
                return Ok(false);
            }
            thread::sleep(Duration::from_millis(10));
        }
        Ok(true)
    }

    #[test]
    fn the_last_one_closes_when_the_next_is_shown_or_midden_quits() -> io::Result<()> {
        let preview = Preview::none();
        let first = show(&preview)?;
        let second = show(&preview)?;
        assert!(goes(first)?);
        assert!(is_running(second)?);
        preview.close();
        assert!(goes(second)?);
        // There is none to close now.
        preview.close();
        Ok(())
    }
}
