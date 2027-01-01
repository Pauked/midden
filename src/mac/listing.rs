//! Lists a folder with the size of everything in it. Never opens a file.

use std::ffi::OsString;
use std::fs::{self, DirEntry, Metadata};
use std::io;
use std::os::macos::fs::MetadataExt;
use std::os::unix::fs::DirEntryExt;
use std::path::Path;

/// How much of a very full folder to look up before handing that over. Most folders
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
    Folder {
        id: u64,
    },
    /// A folder whose contents are only in the cloud, so nothing in it is on
    /// this disk. Opening it would have them fetched, which is slow.
    CloudFolder,
    /// Where another volume is mounted, so nothing in it is on this one.
    OtherVolume,
    /// Anything else, including a symbolic link itself.
    File {
        /// Bytes used on disk.
        size: u64,
        /// How long it is, which can be more or less than that.
        length: u64,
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

/// Whether what is in a folder is only in the cloud. Doesn't open it.
pub fn is_in_cloud(folder: &Path) -> bool {
    let metadata = fs::symlink_metadata(folder);
    metadata.is_ok_and(|metadata| metadata.st_flags() & SF_DATALESS != 0)
}

/// What is in a folder on `volume`. A very full folder is given to `hand_over`
/// in parts as it is looked up, and the rest returned.
///
/// Everything is looked up in order of file number, which is closer to where
/// things are on the disk than the order they are listed in. The names are all
/// read first, as sorting a very full folder a part at a time was no quicker
/// than not sorting it.
pub fn list(
    folder: &Path,
    volume: u64,
    mut hand_over: impl FnMut(Vec<Entry>),
) -> io::Result<Listing> {
    let mut is_partial = false;
    let mut found: Vec<DirEntry> = fs::read_dir(folder)?
        .map_while(|entry| {
            is_partial = entry.is_err();
            entry.ok()
        })
        .collect();
    found.sort_unstable_by_key(DirEntry::ino);

    let mut parts = found.chunks(PART).map(|part| {
        let entries = part.iter().filter_map(|entry| look_up(entry, volume));
        entries.collect::<Vec<Entry>>()
    });
    let mut entries = parts.next().unwrap_or_default();
    for next in parts {
        hand_over(std::mem::replace(&mut entries, next));
    }
    Ok(Listing {
        entries,
        is_partial,
    })
}

/// `None` if it was deleted since the folder was read.
fn look_up(entry: &DirEntry, volume: u64) -> Option<Entry> {
    let kind = match entry.metadata() {
        Ok(metadata) => kind(&metadata, volume),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(_) => Kind::Unreadable,
    };
    let name = entry.file_name();
    Some(Entry { name, kind })
}

fn kind(metadata: &Metadata, volume: u64) -> Kind {
    if metadata.is_dir() {
        if metadata.st_dev() != volume {
            return Kind::OtherVolume;
        }
        return folder(metadata.st_flags(), metadata.st_ino());
    }
    Kind::File {
        size: metadata.st_blocks() * BLOCK,
        length: metadata.len(),
        links: metadata.st_nlink(),
        id: metadata.st_ino(),
        // Before 1970 it is negative, which a disk only says by mistake.
        modified: u64::try_from(metadata.st_mtime()).unwrap_or(0),
    }
}

fn folder(flags: u32, id: u64) -> Kind {
    match flags & SF_DATALESS {
        0 => Kind::Folder { id },
        _ => Kind::CloudFolder,
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, SF_DATALESS, folder};

    #[test]
    fn a_folder_only_in_the_cloud_is_told_apart() {
        let hidden = 0x8000;
        assert_eq!(folder(SF_DATALESS | hidden, 7), Kind::CloudFolder);
        assert_eq!(folder(hidden, 7), Kind::Folder { id: 7 });
    }
}
