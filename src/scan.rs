//! Reads the sizes of everything in a folder. Never writes anything.
//!
//! Several threads list folders at once, because a scan spends nearly all its
//! time waiting for the disk. One thread puts what they find into the tree, a
//! folder at a time, so the tree can be shown while it grows.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use crate::system::bulk::{Buffer, Entry, Folder, Kind, Listing};
use crate::tree::{FolderId, SharedTree};

/// More than this was no faster on an SSD.
const THREADS: usize = 8;
/// Folders handed out at once: enough that no thread waits for the next.
const HANDED_OUT: usize = THREADS * 4;
/// macOS shows the main disk's files at `/` and again here.
pub const SECOND_VIEW: &str = "/System/Volumes/Data";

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
            to_do: Vec::new(),
            waiting: 0,
            is_full: false,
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
    job: Arc<Job>,
    what: What,
}

enum What {
    /// Some of what is in a very full folder, with more to come.
    Part(Vec<Entry>),
    /// The rest. `None` for a folder on another volume, which is left out.
    End(io::Result<Option<Listing>>),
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
        let job = Arc::new(job);
        let hand_over = |part| {
            // If nobody is listening, the end can't be sent either.
            let _ = results.send(Found {
                job: Arc::clone(&job),
                what: What::Part(part),
            });
        };
        let what = What::End(list(&job.path, volume, &mut buffer, hand_over));
        if results.send(Found { job, what }).is_err() {
            return;
        }
    }
}

fn list(
    path: &Path,
    volume: u64,
    buffer: &mut Buffer,
    hand_over: impl FnMut(Vec<Entry>),
) -> io::Result<Option<Listing>> {
    let folder = Folder::open(path)?;
    Ok((folder.volume()? == volume).then(|| folder.list(buffer, hand_over)))
}

/// Builds the tree from what the threads find, and tells them where to look next.
struct Collector<'a> {
    root: &'a Path,
    tree: &'a SharedTree,
    jobs: Sender<Job>,
    /// The last found is looked in first. Folders found together are close
    /// together on the disk, so on an external SSD this is at least a fifth quicker than
    /// taking turns.
    to_do: Vec<Job>,
    /// Folders handed out and not yet back.
    waiting: usize,
    /// The tree has no room for more, so the scan stops.
    is_full: bool,
    /// Files with more than one hard link that have been counted.
    linked: HashSet<u64>,
    unreadable: Vec<PathBuf>,
}

impl Collector<'_> {
    fn collect(mut self, found: &Receiver<Found>) -> io::Result<Vec<PathBuf>> {
        let top = self.tree.lock().top();
        self.to_do.push(Job {
            path: self.root.to_owned(),
            folder: top,
        });
        self.hand_out()?;
        while self.waiting > 0 && !self.tree.is_stopped() && !self.is_full {
            let Found { job, what } = found.recv().map_err(io::Error::other)?;
            match what {
                What::Part(entries) => self.add(&job, entries),
                What::End(listing) => {
                    self.waiting -= 1;
                    self.end(&job, listing);
                }
            }
            self.hand_out()?;
        }
        if self.is_full {
            // Not looked in, so missing from the sizes.
            let to_do = self.to_do.drain(..).map(|job| job.path);
            self.unreadable.extend(to_do);
        }
        self.tree.lock().sort();
        Ok(self.unreadable)
    }

    fn hand_out(&mut self) -> io::Result<()> {
        while !self.is_full
            && self.waiting < HANDED_OUT
            && let Some(job) = self.to_do.pop()
        {
            self.waiting += 1;
            self.jobs
                .send(job)
                .map_err(|_| io::Error::other("the scan stopped unexpectedly"))?;
        }
        Ok(())
    }

    fn end(&mut self, job: &Job, listing: io::Result<Option<Listing>>) {
        let is_all_read = match listing {
            Ok(Some(listing)) => {
                self.add(job, listing.entries);
                !listing.is_partial
            }
            Ok(None) => true,
            Err(_) => false,
        };
        if !is_all_read {
            self.unreadable.push(job.path.clone());
        }
    }

    fn add(&mut self, job: &Job, entries: Vec<Entry>) {
        let mut tree = self.tree.lock();
        for entry in entries {
            if !tree.has_room() {
                self.is_full = true;
                self.unreadable.push(job.path.clone());
                return;
            }
            match entry.kind {
                Kind::Folder => {
                    let path = job.path.join(&entry.name);
                    if !is_second_view(self.root, &path) {
                        let folder = tree.add_folder(job.folder, entry.name);
                        self.to_do.push(Job { path, folder });
                    }
                }
                // Only its name is on this disk, so it is shown empty.
                Kind::CloudFolder => {
                    tree.add_folder(job.folder, entry.name);
                }
                Kind::File {
                    size,
                    links,
                    id,
                    modified,
                } => {
                    if links > 1 && !self.linked.insert(id) {
                        continue;
                    }
                    let file = tree.add_file(job.folder, entry.name, size);
                    tree.set_modified(file, modified);
                }
                Kind::Unreadable => self.unreadable.push(job.path.join(&entry.name)),
            }
        }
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
