//! Scans a folder and writes a record of it to a file, with no window.
//!
//! The last record may be all there is of a drive, so it is replaced only once
//! there is a whole new one of the same folder.

mod unfinished;

use std::fmt::{self, Display, Formatter};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::disk;
use crate::scan::ScanError;
use crate::scan_file::{self, Record};
use crate::size;
use crate::system::connection::{self, Connection};
use crate::system::volumes;
use crate::tree::{SharedTree, Tree};
use unfinished::Unfinished;
pub(crate) use unfinished::{PRIVATE, is_private};

#[derive(Debug, thiserror::Error)]
pub enum Problem {
    #[error("can't open {path}: {source} (is its drive connected?)", path = path.display())]
    NotThere { path: PathBuf, source: io::Error },
    #[error("{path} isn't connected: there is only an empty place for it", path = .0.display())]
    NotConnected(PathBuf),
    #[error(transparent)]
    Scan(#[from] ScanError),
    #[error("can't read {path}, so there is nothing to go by", path = .0.display())]
    Unreadable(PathBuf),
    #[error("the drive with {path} on it went away during the scan", path = .0.display())]
    WentAway(PathBuf),
    #[error("the scan was stopped")]
    Stopped,
    #[error("there are too many files and folders to hold")]
    TooFull,
    #[error("there are no files in {path}, so there is nothing to go by", path = .0.display())]
    Empty(PathBuf),
    #[error("{path} isn't a scan that can be replaced: {source}", path = path.display())]
    NotAScan { path: PathBuf, source: io::Error },
    #[error("{path} is a scan of {root}: use another name", path = path.display(), root = root.display())]
    AnotherFolder { path: PathBuf, root: PathBuf },
    #[error("can't write {path}: {source}", path = path.display())]
    Write { path: PathBuf, source: io::Error },
}

/// What a scan came to.
#[derive(Debug)]
pub struct Report {
    pub root: PathBuf,
    pub file: PathBuf,
    pub files: u64,
    pub folders: u64,
    /// Space used on disk.
    pub bytes: u64,
    pub took: Duration,
    pub unreadable: Vec<PathBuf>,
    /// macOS was hiding some folders from midden.
    pub is_limited: bool,
}

/// Scans `root` with `scan`, which is [`scan::scan`](crate::scan::scan) but for
/// tests, and writes the record to `file`. If it fails, any file there is as it
/// was.
pub fn run(
    root: &Path,
    file: &Path,
    scan: impl FnOnce(&Path, &SharedTree) -> Result<Vec<PathBuf>, ScanError>,
) -> Result<Report, Problem> {
    let start = Instant::now();
    let root = find(root)?;
    // Found out now, and not at the end of a long scan.
    let unfinished = Unfinished::start(file, &root)?;
    let record = record(&root, scan)?;
    unfinished.finish(|to| scan_file::write(&record, to))?;
    let report = Report {
        root,
        file: file.to_owned(),
        files: record.tree.files(),
        folders: record.tree.folders().count() as u64,
        bytes: record.tree.size(record.tree.root()),
        took: start.elapsed(),
        unreadable: record.unreadable,
        is_limited: record.is_limited,
    };
    tracing::info!(
        root = %report.root.display(),
        file = %report.file.display(),
        files = report.files,
        bytes = report.bytes,
        unreadable = report.unreadable.len(),
        took = ?report.took,
        "saved a scan to a file"
    );
    Ok(report)
}

/// The full path of a folder to scan, if it and its drive are there.
pub fn find(root: &Path) -> Result<PathBuf, Problem> {
    let root = root.canonicalize().map_err(|source| Problem::NotThere {
        path: root.to_owned(),
        source,
    })?;
    match connection::left_behind(&root) {
        Some(drive) => Err(Problem::NotConnected(drive)),
        None => Ok(root),
    }
}

/// Scans a folder from [`find`]. Fails unless it is whole.
pub fn record(
    root: &Path,
    scan: impl FnOnce(&Path, &SharedTree) -> Result<Vec<PathBuf>, ScanError>,
) -> Result<Record, Problem> {
    let connection = Connection::to(root).map_err(|source| ScanError::new(root, source))?;
    tracing::info!(root = %root.display(), "scan without a window started");
    let tree = SharedTree::new(Tree::new(root).with_details());
    let unreadable = scan(root, &tree)?;
    if tree.is_stopped() {
        return Err(Problem::Stopped);
    }
    if !connection.has_lasted(&unreadable) {
        return Err(Problem::WentAway(root.to_owned()));
    }
    let tree = tree.into_inner();
    check(&tree, &unreadable, root)?;
    Ok(Record {
        tree,
        time: SystemTime::now(),
        space: disk::space(&volumes::drives(), root),
        is_limited: connection::lacks_full_disk_access(),
        unreadable,
        unnamed: 0,
    })
}

/// Whether a finished scan is worth keeping.
fn check(tree: &Tree, unreadable: &[PathBuf], root: &Path) -> Result<(), Problem> {
    if !tree.has_room() {
        return Err(Problem::TooFull);
    }
    // All or some of what is at the top is missing.
    if unreadable.iter().any(|path| path == root) {
        return Err(Problem::Unreadable(root.to_owned()));
    }
    if tree.files() == 0 {
        return Err(Problem::Empty(root.to_owned()));
    }
    Ok(())
}

impl Display for Report {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let seconds = self.took.as_secs_f64();
        writeln!(f, "Scanned {} in {seconds:.1} s", self.root.display())?;
        let (files, folders) = (
            size::number_of(self.files, "file"),
            size::number_of(self.folders, "folder"),
        );
        let size = size::format(self.bytes);
        writeln!(f, "{files} and {folders}, taking up {size}")?;
        match self.unreadable.len() as u64 {
            0 => writeln!(f, "Everything could be read")?,
            items => writeln!(f, "{} couldn't be read", size::number_of(items, "item"))?,
        }
        write!(f, "Saved to {}", self.file.display())
    }
}
