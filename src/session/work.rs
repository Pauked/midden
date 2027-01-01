//! What a session does in the background: scanning, and opening, saving and
//! comparing scans.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use tracing::{debug, info, warn};

use super::folder::FolderScan;
use super::{Session, last_took};
use crate::cache::{Cache, Saved};
use crate::changes::Changes;
use crate::disk::Disk;
use crate::parts::Parts;
use crate::progress::Progress;
use crate::records::{Record, Records};
use crate::scan::ScanError;
use crate::size;
use crate::tree::{SharedTree, Tree};

/// There can be thousands, mostly in the same few folders.
const MOST_UNREADABLE_LOGGED: usize = 50;

/// A running scan, which ends with what it could not read.
pub type Worker = JoinHandle<Result<Vec<PathBuf>, ScanError>>;

/// Ends with nothing if the saved scan was no good.
type Loader = JoinHandle<Option<(Saved, Option<Changes>, Parts)>>;

/// What is going on in the background.
pub(super) enum Work {
    /// Adding to the tree on show.
    Scan(Progress, Worker),
    /// Reading a saved scan. `None` if it was no good.
    Load(Loader),
    /// Making a new tree to take the place of the one on show.
    Refresh(Progress, Arc<SharedTree>, Worker),
    /// Making one in which only one folder is new.
    Folder(FolderScan),
}

impl Work {
    pub(super) fn is_finished(&self) -> bool {
        match self {
            Self::Scan(_, worker) | Self::Refresh(_, _, worker) => worker.is_finished(),
            Self::Load(loader) => loader.is_finished(),
            Self::Folder(scan) => scan.is_finished(),
        }
    }

    /// What is being added to for later, while the old map is on show.
    pub(super) fn unseen(&self) -> Option<&SharedTree> {
        match self {
            Self::Refresh(_, tree, _) => Some(tree),
            Self::Folder(scan) => Some(&scan.found),
            Self::Scan(..) | Self::Load(_) => None,
        }
    }
}

impl Session {
    /// Notices when work in the background ends. The error is why there is
    /// nothing to show.
    pub fn finish_work(&mut self) -> Result<(), String> {
        if let Some(saving) = self.saving.take_if(|saving| saving.is_finished())
            && let Err(error) = saving.join().unwrap_or_else(|_| Err(stopped()))
        {
            self.show_problem(format!("can't save this scan: {error}"));
        }
        if let Some(comparing) = self.comparing.take_if(|work| work.is_finished()) {
            self.window.show_changes(comparing.join().ok());
        }
        match self.work.take_if(|work| work.is_finished()) {
            None => {}
            Some(Work::Scan(_, worker)) => {
                let unreadable = result(worker)?;
                self.window.finish(unreadable);
                if let Some(problem) = too_full(&self.tree) {
                    self.show_problem(problem);
                }
                self.save();
            }
            Some(Work::Load(loader)) => match loader.join().ok().flatten() {
                Some((saved, changes, parts)) => {
                    self.parts = parts;
                    self.replace_tree(Arc::new(SharedTree::new(saved.tree)), saved.unreadable);
                    self.scanned_at = Some(saved.time);
                    self.space = saved.space;
                    self.is_saved_one = true;
                    self.window.show_changes(changes);
                }
                None => *self = Self::scan(self.root.clone(), self.kept.clone(), self.disk),
            },
            Some(Work::Refresh(_, tree, worker)) => match result(worker) {
                Ok(unreadable) => {
                    let (old, since) = (Arc::clone(&self.tree), self.scanned_at);
                    self.replace_tree(tree, unreadable);
                    if let Some(problem) = too_full(&self.tree) {
                        self.show_problem(problem);
                    }
                    self.is_saved_one = false;
                    self.save();
                    self.compare(old, since);
                }
                Err(problem) => self.show_problem(problem),
            },
            Some(Work::Folder(scan)) => self.finish_folder(scan),
        }
        Ok(())
    }

    pub(super) fn replace_tree(&mut self, tree: Arc<SharedTree>, unreadable: usize) {
        self.window = self
            .window
            .moved_to(&self.tree.read(), &tree.read(), unreadable);
        self.tree = tree;
    }

    /// Notes the time of a scan that has just finished, and saves it.
    fn save(&mut self) {
        let time = self.disk.now();
        self.scanned_at = Some(time);
        self.last_took = last_took(&self.kept.records, &self.root);
        self.space = self.disk.space(&self.root);
        self.trashed = 0;
        self.parts = Parts::default();
        self.keep(time);
    }

    /// Works out what has changed since the scan before, and saves that too.
    pub(super) fn compare(&mut self, old: Arc<SharedTree>, since: Option<SystemTime>) {
        let (Some(since), Some(time)) = (since, self.scanned_at) else {
            return;
        };
        let (new, cache, root) = (
            Arc::clone(&self.tree),
            self.kept.scans.clone(),
            self.root.clone(),
        );
        self.comparing = Some(thread::spawn(move || {
            let start = Instant::now();
            let changes = Changes::between(&old.read(), &new.read(), since);
            let saved = cache.save_changes(&root, &changes, time);
            debug!(is_saved = saved.is_ok(), took = ?start.elapsed(), "compared the scans");
            changes
        }));
    }

    /// Saves the scan on show, in place of the last one.
    pub(super) fn keep(&mut self, time: SystemTime) {
        // Two at once would write the same file.
        if let Some(saving) = self.saving.take() {
            let _ = saving.join();
        }
        let (cache, tree) = (self.kept.scans.clone(), Arc::clone(&self.tree));
        let (unreadable, space) = (self.window.unreadable(), self.space);
        let (root, parts) = (self.root.clone(), self.parts.clone());
        self.saving = Some(thread::spawn(move || {
            let start = Instant::now();
            let saved = cache
                .save(&tree, unreadable, space, time)
                .and_then(|()| cache.save_parts(&root, &parts, time));
            debug!(is_saved = saved.is_ok(), took = ?start.elapsed(), "saved the scan");
            saved
        }));
    }
}

/// Reads the last scan of `root`, and what had changed by then.
pub(super) fn start_loading(root: PathBuf, cache: Cache) -> Loader {
    thread::spawn(move || {
        let start = Instant::now();
        let saved = cache.load(&root);
        let took = start.elapsed();
        match &saved {
            Some(saved) => info!(
                root = %root.display(),
                files = saved.tree.files(),
                bytes = saved.tree.size(saved.tree.root()),
                ?took,
                "opened the saved scan"
            ),
            None => warn!(root = %root.display(), ?took, "the saved scan is no good"),
        }
        saved.map(|saved| (saved, cache.load_changes(&root), cache.load_parts(&root)))
    })
}

/// `records` gets a line about it when it ends.
pub(super) fn start_scan(
    disk: &'static dyn Disk,
    root: PathBuf,
    records: Records,
) -> (Arc<SharedTree>, Worker) {
    let tree = Arc::new(SharedTree::new(Tree::new(&root)));
    let worker = thread::spawn({
        let tree = Arc::clone(&tree);
        move || {
            let start = Instant::now();
            info!(root = %root.display(), "scan started");
            let result = disk.scan(&root, &tree);
            let took = start.elapsed();
            log_scan(&root, &tree, &result, took);
            if let Ok(unreadable) = &result
                && let Err(error) = records.add(record(disk, &root, &tree, unreadable.len(), took))
            {
                warn!("can't add to the scan history: {error}");
            }
            result
        }
    });
    (tree, worker)
}

fn record(
    disk: &dyn Disk,
    root: &Path,
    tree: &SharedTree,
    unreadable: usize,
    took: Duration,
) -> Record {
    let since_1970 = disk.now().duration_since(SystemTime::UNIX_EPOCH);
    let (files, bytes) = {
        let tree = tree.read();
        (tree.files(), tree.size(tree.root()))
    };
    Record {
        root: root.to_owned(),
        time: since_1970.map_or(0, |time| time.as_secs()),
        seconds: took.as_secs_f64(),
        files,
        bytes,
        unreadable: unreadable as u64,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        is_stopped: tree.is_stopped(),
        space: disk.space(root),
    }
}

fn log_scan(
    root: &Path,
    tree: &SharedTree,
    result: &Result<Vec<PathBuf>, ScanError>,
    took: Duration,
) {
    let root = root.display();
    let unreadable = match result {
        Ok(unreadable) => unreadable,
        Err(error) => return warn!(%root, ?took, "scan failed: {error}"),
    };
    if tree.is_stopped() {
        return info!(%root, ?took, "scan stopped, as nobody was looking");
    }
    let (files, bytes) = {
        let tree = tree.lock();
        (tree.files(), tree.size(tree.root()))
    };
    let count = unreadable.len();
    info!(%root, files, bytes, unreadable = count, ?took, "scan finished");
    for path in unreadable.iter().take(MOST_UNREADABLE_LOGGED) {
        debug!(path = %path.display(), "couldn't be read");
    }
}

/// Why some of what was scanned is missing, if there was too much to hold.
fn too_full(tree: &SharedTree) -> Option<String> {
    let tree = tree.read();
    let held = u64::try_from(tree.places()).unwrap_or(u64::MAX);
    (!tree.has_room()).then(|| {
        format!(
            "too many files and folders to show them all: the scan stopped at {}, and the rest isn't in the sizes",
            size::count(held)
        )
    })
}

/// How many things a finished scan could not read, or why it failed.
fn result(worker: Worker) -> Result<usize, String> {
    match worker.join() {
        Ok(Ok(unreadable)) => Ok(unreadable.len()),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err(stopped().to_string()),
    }
}

pub(super) fn stopped() -> std::io::Error {
    std::io::Error::other("the work stopped unexpectedly")
}
