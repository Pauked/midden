//! What the app gets from outside itself, so that tests can stand in for it.

use std::io;
use std::path::{Path, PathBuf};

use crate::cache::Cache;
use crate::disk::{Disk, Drive};
use crate::records::Records;
use crate::settings::Store;
use crate::system::MacDisk;

/// What the app gets from the Mac it runs on.
pub struct Mac {
    pub home: PathBuf,
    pub store: Store,
    /// Where the latest scans are kept.
    pub scans: Cache,
    /// Where there is a line about every scan.
    pub records: Records,
    pub disk: &'static dyn Disk,
    pub drives: fn() -> Vec<Drive>,
    /// Asks for a folder with the usual window.
    pub choose_folder: fn() -> Option<PathBuf>,
    /// Opens a file in the app given, or the usual one.
    pub open: fn(&Path, Option<&Path>) -> io::Result<()>,
    /// Asks for an app with the usual window.
    pub choose_app: fn() -> Option<PathBuf>,
    /// Shows what is in a file without opening it.
    pub quick_look: fn(&Path) -> io::Result<()>,
    /// Shows a file or folder in the Finder.
    pub reveal: fn(&Path) -> io::Result<()>,
    /// Opens a web page in the browser.
    pub visit: fn(&str) -> io::Result<()>,
    /// Moves a file or folder to the Trash.
    pub trash: fn(&Path) -> io::Result<()>,
    /// What midden says it did, if it says so anywhere.
    pub log: Option<PathBuf>,
}

impl Mac {
    /// One where nothing is saved and nothing outside the app happens, to start
    /// from when most of it doesn't matter.
    #[must_use]
    pub fn inert(home: impl Into<PathBuf>) -> Self {
        Self {
            home: home.into(),
            store: Store::default(),
            scans: Cache::default(),
            records: Records::default(),
            disk: &MacDisk,
            drives: Vec::new,
            choose_folder: || None,
            open: |_, _| Ok(()),
            choose_app: || None,
            quick_look: |_| Ok(()),
            reveal: |_| Ok(()),
            visit: |_| Ok(()),
            trash: |_| Ok(()),
            log: None,
        }
    }
}
