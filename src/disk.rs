//! Everything midden asks of a disk, and of the clock. The demo has its own, so
//! nothing real can get into a screenshot.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::apps;
use crate::bulk::Folder;
use crate::scan::{self, ScanError};
use crate::tree::SharedTree;
use crate::volumes;

/// How big a drive is, and how much of it is free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    pub total: u64,
    pub free: u64,
}

pub trait Disk: Sync {
    /// The full path of a folder, or why it can't be opened.
    fn find(&self, path: &Path) -> Result<PathBuf, String>;
    /// What is there now: `true` for a folder, `false` for a file.
    fn is_folder(&self, path: &Path) -> Option<bool>;
    /// The names of the folders directly inside one.
    fn folders_in(&self, folder: &Path) -> Vec<String>;
    /// What to call a drive or folder.
    fn name(&self, path: &Path) -> String;
    /// Adds everything in `root` to `tree`. Returns what could not be read.
    fn scan(&self, root: &Path, tree: &SharedTree) -> Result<Vec<PathBuf>, ScanError>;
    /// Whether a scan of `root` would look inside `folder`, which is below it.
    /// Not if another drive is there.
    fn is_same_drive(&self, root: &Path, folder: &Path) -> bool;
    /// `None` for a folder that is not a whole drive.
    fn space(&self, root: &Path) -> Option<Space>;
    /// The apps that can open a file, starting with the usual one.
    fn apps_for(&self, file: &Path) -> Vec<PathBuf>;
    fn now(&self) -> SystemTime;
}

/// The disks of the Mac this is running on.
pub struct MacDisk;

impl Disk for MacDisk {
    fn find(&self, path: &Path) -> Result<PathBuf, String> {
        match fs::canonicalize(path) {
            Ok(folder) if folder.is_dir() => Ok(folder),
            Ok(_) => Err(format!("{} isn't a folder", path.display())),
            Err(error) => Err(format!("can't open {}: {error}", path.display())),
        }
    }

    fn is_folder(&self, path: &Path) -> Option<bool> {
        Some(fs::symlink_metadata(path).ok()?.is_dir())
    }

    fn folders_in(&self, folder: &Path) -> Vec<String> {
        let Ok(entries) = fs::read_dir(folder) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect()
    }

    fn name(&self, path: &Path) -> String {
        volumes::name(path)
    }

    fn scan(&self, root: &Path, tree: &SharedTree) -> Result<Vec<PathBuf>, ScanError> {
        scan::scan(root, tree)
    }

    fn is_same_drive(&self, root: &Path, folder: &Path) -> bool {
        let volume = |path| Folder::open(path).and_then(|folder| folder.volume()).ok();
        match (volume(root), volume(folder)) {
            (Some(root), Some(folder)) => root == folder,
            // One has gone since, or can't be read. The scan is all there is.
            _ => true,
        }
    }

    fn space(&self, root: &Path) -> Option<Space> {
        volumes::space(&volumes::drives(), root)
    }

    fn apps_for(&self, file: &Path) -> Vec<PathBuf> {
        apps::that_open(file)
    }

    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}
