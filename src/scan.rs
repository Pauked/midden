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

use crate::system::listing::{self, Entry, Kind, Listing};
use crate::system::volumes;
use crate::tree::{FolderId, SharedTree};

/// More than this took more of the processor and no less time on the Mac's own
/// disk, and a scan of a spinning drive with 12 was slower.
const THREADS: usize = 8;
/// For any other SSD, which is waited on for longer. 24 was much slower.
const THREADS_FOR_EXTERNAL_SSD: usize = 12;
/// Folders handed out at once for each thread: enough that none waits for the
/// next.
const HANDED_OUT: usize = 4;
/// macOS shows the main disk's files at `/` and again here.
pub const SECOND_VIEW: &str = "/System/Volumes/Data";

#[derive(Debug, thiserror::Error)]
#[error("can't read {path}: {source}")]
pub struct ScanError {
    path: PathBuf,
    source: io::Error,
}

impl ScanError {
    #[must_use]
    pub fn new(path: &Path, source: io::Error) -> Self {
        Self {
            path: path.to_owned(),
            source,
        }
    }
}

/// Adds `root` and everything below it on the same volume to `tree`, then sorts
/// it. Returns the files and folders that could not be read, so are missing
/// from the sizes. Ends early if the tree is stopped.
///
/// Sizes are the space
/// used on disk; symbolic links are not followed, and a file or folder with
/// several hard links is counted once. Its other names are left out, unless the
/// tree keeps details.
pub fn scan(root: &Path, tree: &SharedTree) -> Result<Vec<PathBuf>, ScanError> {
    let error = |source| ScanError::new(root, source);
    let volume = listing::volume(root).map_err(error)?;

    let threads = threads(root, volume);
    tracing::debug!(threads, "reading folders");
    let (jobs, waiting) = mpsc::channel();
    let (results, found) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    thread::scope(|scope| {
        for _ in 0..threads {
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
            most_waiting: threads * HANDED_OUT,
            is_full: false,
            linked: HashSet::new(),
            folders: volumes::can_link_folders(root).then(HashSet::new),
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
    /// The rest.
    End(io::Result<Listing>),
}

/// Lists folders until there are no more to come.
fn work(waiting: &Mutex<Receiver<Job>>, results: &Sender<Found>, volume: u64) {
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
        let what = What::End(listing::list(&job.path, volume, hand_over));
        if results.send(Found { job, what }).is_err() {
            return;
        }
    }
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
    most_waiting: usize,
    /// The tree has no room for more, so the scan stops.
    is_full: bool,
    /// Files with more than one hard link that have been counted.
    linked: HashSet<u64>,
    /// Folders that have been counted, on a drive where one folder can be in
    /// several places. `None` on any other, to save the memory.
    folders: Option<HashSet<u64>>,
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
            && self.waiting < self.most_waiting
            && let Some(job) = self.to_do.pop()
        {
            self.waiting += 1;
            self.jobs
                .send(job)
                .map_err(|_| io::Error::other("the scan stopped unexpectedly"))?;
        }
        Ok(())
    }

    fn end(&mut self, job: &Job, listing: io::Result<Listing>) {
        let is_all_read = match listing {
            Ok(listing) => {
                self.add(job, listing.entries);
                !listing.is_partial
            }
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
                Kind::Folder { id } => {
                    // The files in it don't say that they are in two places.
                    if let Some(folders) = &mut self.folders
                        && !folders.insert(id)
                    {
                        if tree.has_details() {
                            tree.add_unknown_folder(job.folder, entry.name);
                        }
                        continue;
                    }
                    let path = job.path.join(&entry.name);
                    if !is_second_view(self.root, &path) {
                        let folder = tree.add_folder(job.folder, entry.name);
                        self.to_do.push(Job { path, folder });
                    }
                }
                // Only its name is on this disk, so it is shown empty.
                Kind::CloudFolder | Kind::OtherVolume => {
                    tree.add_unknown_folder(job.folder, entry.name);
                }
                Kind::File {
                    size,
                    length,
                    links,
                    id,
                    modified,
                } => {
                    let has_several = links > 1;
                    if has_several {
                        tree.note_name(id, links, job.folder, &entry.name);
                    }
                    let file = if !has_several || self.linked.insert(id) {
                        let file = tree.add_file(job.folder, entry.name, size);
                        if has_several {
                            tree.note_counted(id, file);
                        }
                        file
                    } else if tree.has_details() {
                        tree.add_other_name(job.folder, entry.name)
                    } else {
                        continue;
                    };
                    tree.set_modified(file, modified);
                    tree.set_length(file, length);
                }
                Kind::Unreadable => self.unreadable.push(job.path.join(&entry.name)),
            }
        }
    }
}

/// How many threads to list folders with, going by the drive.
fn threads(root: &Path, volume: u64) -> usize {
    if !is_own_disk(volume) && volumes::is_solid_state(root) {
        THREADS_FOR_EXTERNAL_SSD
    } else {
        THREADS
    }
}

fn is_own_disk(volume: u64) -> bool {
    ["/", SECOND_VIEW]
        .iter()
        .any(|path| listing::volume(Path::new(path)).is_ok_and(|own| own == volume))
}

/// Whether the scan already covers these files by another path.
fn is_second_view(root: &Path, path: &Path) -> bool {
    path == Path::new(SECOND_VIEW) && root != path
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{is_own_disk, is_second_view};
    use crate::system::listing;

    #[test]
    fn the_macs_own_disk_is_told_from_others() -> std::io::Result<()> {
        assert!(is_own_disk(listing::volume(Path::new("/"))?));
        // Never the Mac's own disk: it holds only what stands for devices.
        assert!(!is_own_disk(listing::volume(Path::new("/dev"))?));
        Ok(())
    }

    #[test]
    fn the_main_disk_is_not_counted_twice() {
        let data = Path::new("/System/Volumes/Data");
        assert!(is_second_view(Path::new("/"), data));
        assert!(!is_second_view(data, data));
        assert!(!is_second_view(Path::new("/"), Path::new("/Users")));
    }
}
