//! Everything midden asks of a disk, and of the clock. The demo has its own, so
//! nothing real can get into a screenshot.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::scan::ScanError;
use crate::tree::SharedTree;

/// How big a drive is, and how much of it is free.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Space {
    pub total: u64,
    pub free: u64,
}

/// One that can be scanned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    pub name: String,
    pub path: PathBuf,
    pub total: u64,
    pub free: u64,
}

/// The space on the drive at `root`, if it is one.
#[must_use]
pub fn space(drives: &[Drive], root: &Path) -> Option<Space> {
    let drive = drives.iter().find(|drive| drive.path == root)?;
    Some(Space {
        total: drive.total,
        free: drive.free,
    })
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
    /// About how many files and folders are on the drive at `root`, without
    /// looking for them. `None` for a folder that is not a whole drive.
    fn items(&self, root: &Path) -> Option<u64>;
    /// The apps that can open a file, starting with the usual one.
    fn apps_for(&self, file: &Path) -> Vec<PathBuf>;
    fn now(&self) -> SystemTime;
}
