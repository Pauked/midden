//! Lists a folder with the size of everything in it. Never opens a file.

use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::os::macos::fs::MetadataExt;
use std::path::Path;

/// How much of a very full folder to read before handing that over. Most folders
/// are far smaller, and are handed over once.
pub const PART: usize = 10_000;
/// From `<sys/stat.h>`. Only in the cloud: a folder that has not been fetched,
/// or a file that has not been downloaded.
const SF_DATALESS: u32 = 0x4000_0000;
/// What `st_blocks` counts in, whatever the disk itself uses.
const BLOCK: u64 = 512;

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub name: OsString,
    pub kind: Kind,
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Folder,
    /// A folder whose contents are only in the cloud, so nothing in it is on
    /// this disk. Opening it would have them fetched, which is slow.
    CloudFolder,
    /// Anything else, including a symbolic link itself.
    File {
        /// Bytes used on disk.
        size: u64,
        links: u64,
        id: u64,
        /// When it was last changed, in seconds since 1970.
        modified: u64,
    },
    Unreadable,
}

/// The end of a folder.
#[derive(Debug)]
pub struct Listing {
    /// All of them, or those since the last part.
    pub entries: Vec<Entry>,
    /// The listing stopped early, so some entries are missing.
    pub is_partial: bool,
}

/// The number of the volume a folder is on, without opening the folder.
pub fn volume(folder: &Path) -> io::Result<u64> {
    let metadata = fs::symlink_metadata(folder)?;
    if metadata.is_dir() {
        Ok(metadata.st_dev())
    } else {
        Err(io::ErrorKind::NotADirectory.into())
    }
}

/// A very full folder is given to `hand_over` in parts as it is read, and the
/// rest returned.
pub fn list(folder: &Path, mut hand_over: impl FnMut(Vec<Entry>)) -> io::Result<Listing> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder)? {
        let Ok(entry) = entry else {
            return Ok(Listing {
                entries,
                is_partial: true,
            });
        };
        let kind = match entry.metadata() {
            Ok(metadata) => kind(&metadata),
            // Deleted since the folder was read.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => Kind::Unreadable,
        };
        let name = entry.file_name();
        entries.push(Entry { name, kind });
        if entries.len() >= PART {
            hand_over(std::mem::take(&mut entries));
        }
    }
    Ok(Listing {
        entries,
        is_partial: false,
    })
}

fn kind(metadata: &Metadata) -> Kind {
    if metadata.is_dir() {
        return folder(metadata.st_flags());
    }
    Kind::File {
        size: metadata.st_blocks() * BLOCK,
        links: metadata.st_nlink(),
        id: metadata.st_ino(),
        // Before 1970 it is negative, which a disk only says by mistake.
        modified: u64::try_from(metadata.st_mtime()).unwrap_or(0),
    }
}

fn folder(flags: u32) -> Kind {
    match flags & SF_DATALESS {
        0 => Kind::Folder,
        _ => Kind::CloudFolder,
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, SF_DATALESS, folder};

    #[test]
    fn a_folder_only_in_the_cloud_is_told_apart() {
        let hidden = 0x8000;
        assert_eq!(folder(SF_DATALESS | hidden), Kind::CloudFolder);
        assert_eq!(folder(hidden), Kind::Folder);
    }
}
