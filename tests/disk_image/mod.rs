//! A small disk made for a test, which can be unplugged.

use std::error::Error;
use std::path::PathBuf;
use std::process::Command;

use tempfile::{TempDir, tempdir};

/// An empty disk in the older Mac format, HFS+, which is put away when dropped.
pub struct HfsDisk {
    folder: TempDir,
}

impl HfsDisk {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let disk = Self { folder: tempdir()? };
        let image = disk.folder.path().join("disk.dmg");
        let create = ["create", "-size", "20m", "-fs", "HFS+J", "-volname", "test"];
        hdiutil(Command::new("hdiutil").args(create).arg(&image))?;
        let attach = ["attach", "-nobrowse", "-mountpoint"];
        let mut attach_to = Command::new("hdiutil");
        hdiutil(attach_to.args(attach).arg(disk.path()).arg(&image))?;
        Ok(disk)
    }

    pub fn path(&self) -> PathBuf {
        self.folder.path().join("mounted")
    }

    /// As if its cable were pulled out.
    pub fn unplug(&self) -> Result<(), Box<dyn Error>> {
        let mut detach = Command::new("hdiutil");
        hdiutil(detach.args(["detach", "-force"]).arg(self.path()))
    }
}

impl Drop for HfsDisk {
    fn drop(&mut self) {
        // Nothing is mounted there any more once it has been unplugged.
        if self.path().exists()
            && let Err(error) = self.unplug()
        {
            eprintln!("can't put the test disk away: {error}");
        }
    }
}

fn hdiutil(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let output = command.output()?;
    match output.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&output.stderr).into()),
    }
}
