//! Whether a drive is there, and stays there. Only ever reads.

use std::fs::{self, File};
use std::io;
use std::os::macos::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::listing;
use crate::scan::SECOND_VIEW;

const VOLUMES: &str = "/Volumes";
/// From `<sys/errno.h>`: "Device not configured", which is what reading a drive
/// says once its cable is out, even before macOS notices.
const ENXIO: i32 = 6;
/// Only apps with Full Disk Access can list it.
const NEEDS_ACCESS: &str = "/Library/Application Support/com.apple.TCC";

/// The folder left behind when a drive goes away without being ejected has
/// its name, but is on the Mac's own disk. This is the drive's place in
/// `/Volumes` if that is all there is of the one `folder` is on.
#[must_use]
pub fn left_behind(folder: &Path) -> Option<PathBuf> {
    let below = folder.strip_prefix(SECOND_VIEW);
    let folder = below.map_or(folder.to_owned(), |below| Path::new("/").join(below));
    let name = folder.strip_prefix(VOLUMES).ok()?.iter().next()?;
    let drive = Path::new(VOLUMES).join(name);
    let is_own = |volumes| listing::volume(&drive).is_ok_and(|volume| volume == volumes);
    listing::volume(Path::new(VOLUMES))
        .is_ok_and(is_own)
        .then_some(drive)
}

/// A folder kept open, so that it can be told whether its drive went away, even
/// if it has come back since.
pub struct Connection {
    path: PathBuf,
    folder: File,
    volume: u64,
}

impl Connection {
    pub fn to(folder: &Path) -> io::Result<Self> {
        Ok(Self {
            path: folder.to_owned(),
            folder: File::open(folder)?,
            volume: listing::volume(folder)?,
        })
    }

    /// Whether the drive has been there all along. `unreadable` is what a scan
    /// could not read, which may be because of that.
    #[must_use]
    pub fn has_lasted(&self, unreadable: &[PathBuf]) -> bool {
        let is_same = |volume| volume == self.volume;
        let opened = self.folder.metadata().map(|folder| folder.st_dev());
        opened.is_ok_and(is_same)
            && listing::volume(&self.path).is_ok_and(is_same)
            && fs::read_dir(&self.path).is_ok()
            && !unreadable.iter().any(|path| is_unplugged(path))
    }
}

fn is_unplugged(path: &Path) -> bool {
    let error = match fs::symlink_metadata(path) {
        Ok(found) if found.is_dir() => fs::read_dir(path).err(),
        Ok(_) => None,
        Err(error) => Some(error),
    };
    error.is_some_and(|error| error.raw_os_error() == Some(ENXIO))
}

/// Whether macOS is hiding some folders from midden.
#[must_use]
pub fn lacks_full_disk_access() -> bool {
    fs::read_dir(NEEDS_ACCESS).is_err_and(|error| error.kind() == io::ErrorKind::PermissionDenied)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::left_behind;

    #[test]
    fn only_folders_among_the_volumes_can_be_left_behind() {
        for path in ["/", "/Users", "/Volumes", "/Volumes/not a drive/films"] {
            assert_eq!(left_behind(Path::new(path)), None, "{path}");
        }
    }
}
