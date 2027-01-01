//! Keeps the latest scan of each folder, to show again without waiting.
//!
//! A file holds names of everything in the folder, so only the user can read
//! it. All of it can be thrown away at any time.

use std::ffi::OsStr;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::changes::Changes;
use crate::changes_file;
use crate::disk::Space;
use crate::parts::Parts;
use crate::tree::{FolderId, SharedTree, Tree};

/// Change the number when the layout of the file changes.
pub(crate) const MAGIC: &[u8; 14] = b"midden scan 3\n";
const EXTENSION: &str = "scan";
/// What had changed since the scan before, in a file beside it.
const CHANGES: &str = "changes";
/// Which folders have been scanned again since, in another.
const PARTS: &str = "parts";
/// How many folders to remember. A drive with millions of files takes hundreds
/// of megabytes.
const MOST: usize = 10;

const FOLDER: u8 = 0;
const FILE: u8 = 1;

/// Where scans are kept. The default keeps nothing, for tests.
#[derive(Debug, Clone, Default)]
pub struct Cache(Option<PathBuf>);

pub struct Saved {
    pub tree: Tree,
    /// How many files and folders the scan could not read.
    pub unreadable: usize,
    /// As it was at the time, if it was a whole drive.
    pub space: Option<Space>,
    pub time: SystemTime,
}

impl Cache {
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self(Some(folder))
    }

    /// When the folder was last scanned, if that scan is still kept.
    #[must_use]
    pub fn saved_at(&self, root: &Path) -> Option<SystemTime> {
        fs::metadata(self.file(root)?).ok()?.modified().ok()
    }

    /// The last scan of a folder. `None` if there is none, or it is damaged.
    #[must_use]
    pub fn load(&self, root: &Path) -> Option<Saved> {
        let time = self.saved_at(root)?;
        let bytes = fs::read(self.file(root)?).ok()?;
        let (tree, unreadable, space) = decode(&bytes)?;
        // Two paths could, just possibly, share a file name.
        (tree.path(tree.root()) == root).then_some(Saved {
            tree,
            unreadable,
            space,
            time,
        })
    }

    /// Keeps a scan finished at `time` in place of the last one of the same folder.
    pub fn save(
        &self,
        tree: &SharedTree,
        unreadable: usize,
        space: Option<Space>,
        time: SystemTime,
    ) -> io::Result<()> {
        let (root, bytes) = {
            let tree = tree.read();
            (tree.path(tree.root()), encode(&tree, unreadable, space)?)
        };
        let (Some(folder), Some(file)) = (&self.0, self.file(&root)) else {
            return Ok(());
        };
        write(folder, &file, &bytes, time)?;
        forget_oldest(folder)
    }

    /// Keeps what had changed by the scan of `root` finished at `time`.
    pub fn save_changes(&self, root: &Path, changes: &Changes, time: SystemTime) -> io::Result<()> {
        let (Some(folder), Some(file)) = (&self.0, self.file(root)) else {
            return Ok(());
        };
        let bytes = changes_file::encode(changes)?;
        write(folder, &file.with_extension(CHANGES), &bytes, time)
    }

    /// What had changed by the last scan of a folder. `None` if that isn't known.
    #[must_use]
    pub fn load_changes(&self, root: &Path) -> Option<Changes> {
        let file = self.file(root)?.with_extension(CHANGES);
        let time = fs::metadata(&file).ok()?.modified().ok()?;
        // They go with one scan, and there may have been another since.
        if self.saved_at(root)? != time {
            return None;
        }
        changes_file::decode(&fs::read(file).ok()?)
    }

    /// Keeps which folders have been scanned again since the scan of `root`
    /// finished at `time`.
    pub fn save_parts(&self, root: &Path, parts: &Parts, time: SystemTime) -> io::Result<()> {
        let (Some(folder), Some(file)) = (&self.0, self.file(root)) else {
            return Ok(());
        };
        let file = file.with_extension(PARTS);
        match parts.is_empty() {
            true => remove(&file),
            false => write(folder, &file, &parts.encode(), time),
        }
    }

    /// The folders scanned again since the last scan of `root`.
    #[must_use]
    pub fn load_parts(&self, root: &Path) -> Parts {
        let load = || {
            let file = self.file(root)?.with_extension(PARTS);
            let time = fs::metadata(&file).ok()?.modified().ok()?;
            // As with the changes, they may be of an older scan.
            let is_of_this = self.saved_at(root)? == time;
            is_of_this.then(|| Parts::decode(&fs::read(file).ok()?))?
        };
        load().unwrap_or_default()
    }

    /// How many scans are kept, and how many bytes they take up.
    #[must_use]
    pub fn usage(&self) -> (usize, u64) {
        let scans = self.0.as_deref().and_then(|folder| scans(folder).ok());
        let scans = scans.unwrap_or_default();
        let files = scans.iter().flat_map(|scan| {
            [
                scan.clone(),
                scan.with_extension(CHANGES),
                scan.with_extension(PARTS),
            ]
        });
        let sizes = files.filter_map(|path| fs::metadata(path).ok());
        (scans.len(), sizes.map(|file| file.len()).sum())
    }

    /// Forgets every scan.
    pub fn clear(&self) -> io::Result<()> {
        match &self.0 {
            Some(folder) => scans(folder)?.iter().try_for_each(|scan| forget(scan)),
            None => Ok(()),
        }
    }

    fn file(&self, root: &Path) -> Option<PathBuf> {
        let name = format!("{:016x}", checksum(root.as_os_str().as_bytes()));
        Some(self.0.as_ref()?.join(name).with_extension(EXTENSION))
    }
}

fn scans(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let files = fs::read_dir(folder)?.flatten().map(|entry| entry.path());
    Ok(files
        .filter(|path| path.extension() == Some(OsStr::new(EXTENSION)))
        .collect())
}

fn forget_oldest(folder: &Path) -> io::Result<()> {
    let mut scans: Vec<(SystemTime, PathBuf)> = scans(folder)?
        .into_iter()
        .filter_map(|path| Some((fs::metadata(&path).ok()?.modified().ok()?, path)))
        .collect();
    scans.sort();
    let extra = scans.len().saturating_sub(MOST);
    scans
        .iter()
        .take(extra)
        .try_for_each(|(_, path)| forget(path))
}

/// Removes a scan, and what goes with it.
fn forget(scan: &Path) -> io::Result<()> {
    remove(&scan.with_extension(CHANGES))?;
    remove(&scan.with_extension(PARTS))?;
    fs::remove_file(scan)
}

/// Removes a file, if there is one.
fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Only the user can read it, and its date is `time`.
pub(crate) fn write(folder: &Path, file: &Path, bytes: &[u8], time: SystemTime) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    // Written beside it and moved into place, so a crash can't leave half.
    let mut unfinished = file.as_os_str().to_owned();
    unfinished.push(".new");
    let mut writer = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&unfinished)?;
    writer.write_all(bytes)?;
    writer.set_modified(time)?;
    fs::rename(&unfinished, file)
}

/// The tree in the order it was found, so a folder comes before what is in it.
fn encode(tree: &Tree, unreadable: usize, space: Option<Space>) -> io::Result<Vec<u8>> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend((unreadable as u64).to_le_bytes());
    // No drive has no size, so zeros mean it was not one.
    let Space { total, free } = space.unwrap_or(Space { total: 0, free: 0 });
    bytes.extend(total.to_le_bytes());
    bytes.extend(free.to_le_bytes());
    // Where each one goes in the file, as anything removed is left out.
    let mut places: Vec<u32> = Vec::new();
    for (place, id) in tree.nodes().enumerate() {
        places.resize(id.index() + 1, 0);
        places[id.index()] = u32::try_from(place).map_err(io::Error::other)?;
        let name = tree.name(id).as_bytes();
        let parent = places[tree.parent(id).unwrap_or(id).index()];
        let length = u16::try_from(name.len()).map_err(io::Error::other)?;
        let is_folder = tree.is_folder(id);
        // A folder's size is added up again from what is in it.
        let size = if is_folder { 0 } else { tree.size(id) };
        bytes.push(if is_folder { FOLDER } else { FILE });
        bytes.extend(parent.to_le_bytes());
        bytes.extend(size.to_le_bytes());
        bytes.extend(tree.modified(id).unwrap_or(0).to_le_bytes());
        bytes.extend(length.to_le_bytes());
        bytes.extend(name);
    }
    bytes.extend(checksum(&bytes).to_le_bytes());
    Ok(bytes)
}

pub(crate) fn decode(bytes: &[u8]) -> Option<(Tree, usize, Option<Space>)> {
    let (contents, expected) = bytes.split_last_chunk::<8>()?;
    if checksum(contents) != u64::from_le_bytes(*expected) {
        return None;
    }
    let mut rest = contents.strip_prefix(MAGIC)?;
    let unreadable = u64::from_le_bytes(take(&mut rest)?);
    let space = Space {
        total: u64::from_le_bytes(take(&mut rest)?),
        free: u64::from_le_bytes(take(&mut rest)?),
    };

    let mut tree: Option<Tree> = None;
    // Where each folder went, by its place in the file.
    let mut folders: Vec<Option<FolderId>> = Vec::new();
    while !rest.is_empty() {
        let [kind] = take(&mut rest)?;
        let parent = u32::from_le_bytes(take(&mut rest)?);
        let size = u64::from_le_bytes(take(&mut rest)?);
        let modified = u64::from_le_bytes(take(&mut rest)?);
        let length = u16::from_le_bytes(take(&mut rest)?);
        let (name, after) = rest.split_at_checked(length.into())?;
        rest = after;
        let name = OsStr::from_bytes(name);
        let Some(tree) = &mut tree else {
            let root = tree.insert(Tree::new(name));
            folders.push(Some(root.top()));
            continue;
        };
        // More than a tree can hold, so it can't be from a scan.
        if !tree.has_room() {
            return None;
        }
        let parent = (*folders.get(usize::try_from(parent).ok()?)?)?;
        folders.push(if kind == FOLDER {
            Some(tree.add_folder(parent, name))
        } else {
            let file = tree.add_file(parent, name, size);
            tree.set_modified(file, modified);
            None
        });
    }
    let mut tree = tree?;
    tree.sort();
    let space = (space.total > 0).then_some(space);
    Some((tree, usize::try_from(unreadable).ok()?, space))
}

pub fn take<const N: usize>(rest: &mut &[u8]) -> Option<[u8; N]> {
    let (first, after) = rest.split_first_chunk::<N>()?;
    *rest = after;
    Some(*first)
}

/// FNV-1a: short, and the same in every version, unlike the standard library's.
pub fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, &byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}
