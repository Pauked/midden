//! The disks of the Mac this is running on.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{apps, connection, listing, volumes};
use crate::disk::{self, Disk, Space};
use crate::scan::{self, ScanError};
use crate::tree::SharedTree;

/// Where Time Machine puts its backups on HFS+, at the top of the drive.
const BACKUPS: &str = "Backups.backupdb";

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

    fn is_package(&self, folder: &Path) -> bool {
        apps::is_package(folder)
    }

    fn has_gone(&self, path: &Path) -> bool {
        let is_missing = |error: io::Error| error.kind() == io::ErrorKind::NotFound;
        fs::symlink_metadata(path).is_err_and(is_missing)
            && path
                .parent()
                .is_some_and(|parent| fs::read_dir(parent).is_ok())
    }

    fn is_connected(&self, root: &Path) -> bool {
        self.is_folder(root) == Some(true) && connection::left_behind(root).is_none()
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
        match (listing::volume(root), listing::volume(folder)) {
            (Ok(root), Ok(folder)) => root == folder,
            // One has gone since, or can't be read. The scan is all there is.
            _ => true,
        }
    }

    fn why_not_alone(&self, root: &Path, folder: &Path) -> Option<&'static str> {
        if folder.iter().any(|name| name == BACKUPS) {
            return Some(
                "a folder can be in several of these backups, so only a scan of everything counts it once",
            );
        }
        if !self.is_same_drive(root, folder) {
            return Some("another drive is there now");
        }
        listing::is_in_cloud(folder)
            .then_some("what is in it is only in the cloud, and looking would fetch it")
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
