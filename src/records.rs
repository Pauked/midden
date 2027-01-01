//! A record of every scan: when, how long it took and what it came to. It has
//! no names in it but that of the folder scanned.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::cache;
use crate::disk::Space;

/// The oldest go once there are more. This many take up about 250 KB.
const MOST: usize = 1_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// The drive or folder that was scanned.
    pub root: PathBuf,
    /// When it ended, in seconds since 1970.
    pub time: u64,
    pub seconds: f64,
    /// Those read by then, if it was stopped.
    pub files: u64,
    pub bytes: u64,
    /// How many files and folders it could not read.
    pub unreadable: u64,
    /// The midden that did it.
    pub version: String,
    /// It was stopped, so its numbers are not those of the whole folder.
    #[serde(default)]
    pub is_stopped: bool,
    /// How full the drive was, if it was a whole one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<Space>,
}

/// From one scan of a folder to the next that finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difference {
    pub files: i64,
    pub bytes: i64,
}

impl Record {
    #[must_use]
    pub fn files_a_second(&self) -> Option<u64> {
        (self.seconds > 0.0).then(|| (self.files as f64 / self.seconds).round() as u64)
    }
}

/// What had changed by the record at `index` since the last finished scan of
/// the same folder. `records` go from the oldest to the newest.
#[must_use]
pub fn since_last(records: &[Record], index: usize) -> Option<Difference> {
    let record = records.get(index).filter(|record| !record.is_stopped)?;
    let is_same = |last: &&Record| last.root == record.root && !last.is_stopped;
    let last = records[..index].iter().rev().find(is_same)?;
    let between = |new: u64, old: u64| new.cast_signed().wrapping_sub(old.cast_signed());
    Some(Difference {
        files: between(record.files, last.files),
        bytes: between(record.bytes, last.bytes),
    })
}

/// How many seconds the last finished scan of `root` took. `records` go from the
/// oldest to the newest.
#[must_use]
pub fn last_took(records: &[Record], root: &Path) -> Option<f64> {
    let is_same = |record: &&Record| record.root == root && !record.is_stopped;
    records.iter().rev().find(is_same).map(|last| last.seconds)
}

/// Where they are kept, from the oldest to the newest. The default keeps
/// nothing, for tests.
#[derive(Debug, Clone, Default)]
pub struct Records(Option<PathBuf>);

#[derive(Default, Serialize, Deserialize)]
struct Contents {
    #[serde(default)]
    scan: Vec<Record>,
}

/// Two scans can end at once, and each reads the file before it writes.
static WRITING: Mutex<()> = Mutex::new(());

impl Records {
    #[must_use]
    pub fn new(file: PathBuf) -> Self {
        Self(Some(file))
    }

    /// None if there is no file yet.
    pub fn load(&self) -> io::Result<Vec<Record>> {
        let Some(file) = &self.0 else {
            return Ok(Vec::new());
        };
        match fs::read_to_string(file) {
            Ok(text) => {
                let contents: Contents = toml::from_str(&text).map_err(io::Error::other)?;
                Ok(contents.scan)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    /// Fails if the file can't be read, and leaves it as it is.
    pub fn add(&self, record: Record) -> io::Result<()> {
        let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut scan = self.load()?;
        scan.push(record);
        scan.drain(..scan.len().saturating_sub(MOST));
        self.save(scan)
    }

    /// Forgets every one.
    pub fn clear(&self) -> io::Result<()> {
        self.replace(Vec::new())
    }

    /// Keeps these and no others.
    pub fn replace(&self, records: Vec<Record>) -> io::Result<()> {
        let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        self.save(records)
    }

    fn save(&self, scan: Vec<Record>) -> io::Result<()> {
        let Some((file, folder)) = self.file() else {
            return Ok(());
        };
        let text = toml::to_string(&Contents { scan }).map_err(io::Error::other)?;
        cache::write(folder, file, text.as_bytes(), SystemTime::now())
    }

    fn file(&self) -> Option<(&Path, &Path)> {
        let file = self.0.as_deref()?;
        Some((file, file.parent()?))
    }
}
