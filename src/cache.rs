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

use crate::disk::Space;
use crate::tree::{FolderId, SharedTree, Tree};

/// Change the number when the layout of the file changes.
const MAGIC: &[u8] = b"midden scan 3\n";
const EXTENSION: &str = "scan";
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
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
        // Written beside it and moved into place, so a crash can't leave half.
        let unfinished = file.with_extension("new");
        let mut writer = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&unfinished)?;
        writer.write_all(&bytes)?;
        writer.set_modified(time)?;
        fs::rename(&unfinished, &file)?;
        forget_oldest(folder)
    }

    /// How many scans are kept, and how many bytes they take up.
    #[must_use]
    pub fn usage(&self) -> (usize, u64) {
        let scans = self.0.as_deref().and_then(|folder| scans(folder).ok());
        let scans = scans.unwrap_or_default();
        let sizes = scans.iter().filter_map(|path| fs::metadata(path).ok());
        (scans.len(), sizes.map(|file| file.len()).sum())
    }

    /// Forgets every scan.
    pub fn clear(&self) -> io::Result<()> {
        match &self.0 {
            Some(folder) => scans(folder)?.iter().try_for_each(fs::remove_file),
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
        .try_for_each(|(_, path)| fs::remove_file(path))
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

fn decode(bytes: &[u8]) -> Option<(Tree, usize, Option<Space>)> {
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

fn take<const N: usize>(rest: &mut &[u8]) -> Option<[u8; N]> {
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
