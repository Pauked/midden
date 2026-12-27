//! Reads the sizes of everything in a folder. Never writes anything.
//!
//! Several threads list folders at once, because a scan spends nearly all its
//! time waiting for the disk. One thread puts what they find into the tree, a
//! folder at a time, so the tree can be shown while it grows.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;

use crate::bulk::{Buffer, Folder, Kind, Listing};
use crate::tree::{FolderId, SharedTree};

/// More than this was no faster on an SSD.
const THREADS: usize = 8;
/// macOS shows the main disk's files at `/` and again here.
const SECOND_VIEW: &str = "/System/Volumes/Data";

#[derive(Debug, thiserror::Error)]
#[error("can't read {path}: {source}")]
pub struct ScanError {
    path: PathBuf,
    source: io::Error,
}

/// Adds `root` and everything below it on the same volume to `tree`, then sorts
/// it. Returns the files and folders that could not be read, so are missing
/// from the sizes. Ends early if the tree is stopped.
///
/// Sizes are the space
/// used on disk; symbolic links are not followed, and a file with several hard
/// links is counted once.
pub fn scan(root: &Path, tree: &SharedTree) -> Result<Vec<PathBuf>, ScanError> {
    let error = |source| ScanError {
        path: root.to_owned(),
        source,
    };
    let volume = Folder::open(root)
        .and_then(|folder| folder.volume())
        .map_err(error)?;

    let (jobs, waiting) = mpsc::channel();
    let (results, found) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    thread::scope(|scope| {
        for _ in 0..THREADS {
            let (waiting, results) = (&waiting, results.clone());
            thread::Builder::new().spawn_scoped(scope, move || work(waiting, &results, volume))?;
        }
        // Only the threads hold senders now, so `found` ends if they all stop.
        drop(results);
        let collector = Collector {
            root,
            tree,
            jobs,
            waiting: 0,
            linked: HashSet::new(),
            unreadable: Vec::new(),
        };
        collector.collect(&found)
    })
    .map_err(error)
}

struct Job {
    path: PathBuf,
    folder: FolderId,
}

struct Found {
    job: Job,
    /// `None` for a folder on another volume, which is left out.
    listing: io::Result<Option<Listing>>,
}

/// Lists folders until there are no more to come.
fn work(waiting: &Mutex<Receiver<Job>>, results: &Sender<Found>, volume: u64) {
    let mut buffer = Buffer::default();
    loop {
        let job = waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv();
        let Ok(job) = job else { return };
        let listing = list(&job.path, volume, &mut buffer);
        if results.send(Found { job, listing }).is_err() {
            return;
        }
    }
}

fn list(path: &Path, volume: u64, buffer: &mut Buffer) -> io::Result<Option<Listing>> {
    let folder = Folder::open(path)?;
    Ok((folder.volume()? == volume).then(|| folder.list(buffer)))
}

/// Builds the tree from what the threads find, and tells them where to look next.
struct Collector<'a> {
    root: &'a Path,
    tree: &'a SharedTree,
    jobs: Sender<Job>,
    /// Folders handed out and not yet back.
    waiting: usize,
    /// Files with more than one hard link that have been counted.
    linked: HashSet<u64>,
    unreadable: Vec<PathBuf>,
}

impl Collector<'_> {
    fn collect(mut self, found: &Receiver<Found>) -> io::Result<Vec<PathBuf>> {
        let top = self.tree.lock().top();
        self.look_in(self.root.to_owned(), top)?;
        while self.waiting > 0 && !self.tree.is_stopped() {
            let Found { job, listing } = found.recv().map_err(io::Error::other)?;
            self.waiting -= 1;
            match listing {
                Ok(Some(listing)) => self.add(&job, listing)?,
                Ok(None) => {}
                Err(_) => self.unreadable.push(job.path),
            }
        }
        self.tree.lock().sort();
        Ok(self.unreadable)
    }

    fn look_in(&mut self, path: PathBuf, folder: FolderId) -> io::Result<()> {
        self.waiting += 1;
        self.jobs
            .send(Job { path, folder })
            .map_err(|_| io::Error::other("the scan stopped unexpectedly"))
    }

    fn add(&mut self, job: &Job, listing: Listing) -> io::Result<()> {
        if listing.is_partial {
            self.unreadable.push(job.path.clone());
        }
        let mut tree = self.tree.lock();
        for entry in listing.entries {
            match entry.kind {
                Kind::Folder => {
                    let path = job.path.join(&entry.name);
                    if !is_second_view(self.root, &path) {
                        let folder = tree.add_folder(job.folder, entry.name);
                        self.look_in(path, folder)?;
                    }
                }
                Kind::File { size, links, id } => {
                    if links > 1 && !self.linked.insert(id) {
                        continue;
                    }
                    tree.add_file(job.folder, entry.name, size);
                }
                Kind::Unreadable => self.unreadable.push(job.path.join(&entry.name)),
            }
        }
        Ok(())
    }
}

/// Whether the scan already covers these files by another path.
fn is_second_view(root: &Path, path: &Path) -> bool {
    path == Path::new(SECOND_VIEW) && root != path
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::is_second_view;

    #[test]
    fn the_main_disk_is_not_counted_twice() {
        let data = Path::new("/System/Volumes/Data");
        assert!(is_second_view(Path::new("/"), data));
        assert!(!is_second_view(data, data));
        assert!(!is_second_view(Path::new("/"), Path::new("/Users")));
    }
}
