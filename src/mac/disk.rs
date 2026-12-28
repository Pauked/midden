//! The disks of the Mac this is running on.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::bulk::Folder;
use super::{apps, volumes};
use crate::disk::{self, Disk, Space};
use crate::scan::{self, ScanError};
use crate::tree::SharedTree;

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
        disk::space(&volumes::drives(), root)
    }

    fn items(&self, root: &Path) -> Option<u64> {
        volumes::items(root)
    }

    fn apps_for(&self, file: &Path) -> Vec<PathBuf> {
        apps::that_open(file)
    }

    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}
