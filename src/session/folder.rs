//! Scanning one folder again, and putting what is found into the scan that it
//! is part of.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use tracing::{info, warn};

use super::Session;
use super::missing::what_has_gone;
use super::work::{Work, stopped};
use crate::disk::Disk;
use crate::problem::name;
use crate::progress::Progress;
use crate::tree::{SharedTree, Tree};

pub(super) struct FolderScan {
    path: PathBuf,
    pub(super) progress: Progress,
    /// Only what is in the folder.
    pub(super) found: Arc<SharedTree>,
    /// Ends with why the map has to stay as it was, if it does.
    worker: JoinHandle<Result<Newer, String>>,
}

/// A whole scan with one folder newer than the rest.
struct Newer {
    tree: Tree,
    /// The folder now missing from it, as it isn't on the disk any more.
    gone: Option<PathBuf>,
    /// How many files and folders in the folder could not be read.
    unreadable: usize,
    /// What is in the Trash is in the folder.
    has_trash: bool,
}

impl FolderScan {
    pub(super) fn is_finished(&self) -> bool {
        self.worker.is_finished()
    }

    pub(super) fn name(&self) -> String {
        name(&self.path)
    }
}

impl Session {
    /// Scans only one folder again, leaving the map as it is until that is done.
    pub fn refresh_folder(&mut self, path: PathBuf) {
        if path == self.root {
            return self.refresh();
        }
        if self.work.is_some() {
            return;
        }
        self.notice = None;
        self.problem = None;
        let items = {
            let tree = self.tree.read();
            let Some(folder) = tree.folder_at(&path) else {
                return;
            };
            // About as many folders to a file as everywhere else.
            let items = u128::from(tree.files_in(folder)) * tree.places() as u128;
            u64::try_from(items / u128::from(tree.files().max(1))).ok()
        };
        let found = Arc::new(SharedTree::new(Tree::new(&path).with_links()));
        let worker = thread::spawn({
            let (disk, root, path) = (self.disk, self.root.clone(), path.clone());
            let (found, whole) = (Arc::clone(&found), Arc::clone(&self.tree));
            move || scan(disk, &root, &path, &found, &whole)
        });
        self.work = Some(Work::Folder(FolderScan {
            path,
            progress: Progress::start(items),
            found,
            worker,
        }));
    }

    pub(super) fn finish_folder(&mut self, scan: FolderScan) {
        let newer = scan
            .worker
            .join()
            .unwrap_or_else(|_| Err(stopped().to_string()));
        let newer = match newer {
            Ok(newer) => newer,
            Err(_) if self.is_disconnected() => return self.show_problem(self.disconnected()),
            Err(problem) => return self.show_problem(problem),
        };
        let path = newer.gone.as_ref().unwrap_or(&scan.path).clone();
        let held = self.parts.holding(&path).map(|part| part.time);
        let since = held.or(self.scanned_at);
        let old = Arc::clone(&self.tree);
        // Only how many there were is known, not which were in this folder, so
        // it can say too many until the next whole scan.
        let unreadable = newer.unreadable.max(self.window.unreadable());
        self.replace_tree(Arc::new(SharedTree::new(newer.tree)), unreadable);
        self.notice = Some(match newer.gone {
            Some(gone) => format!("{} has gone, so it's off the map", name(&gone)),
            None => format!("Scanned {} again", name(&path)),
        });
        self.parts.add(path, self.disk.now());
        self.space = self.disk.space(&self.root);
        if newer.has_trash {
            // It is on the map now.
            self.trashed = 0;
        }
        if let Some(time) = self.scanned_at {
            self.keep(time);
        }
        self.compare(old, since);
    }
}

fn scan(
    disk: &dyn Disk,
    root: &Path,
    path: &Path,
    found: &SharedTree,
    whole: &SharedTree,
) -> Result<Newer, String> {
    let start = Instant::now();
    let shown = path.display();
    info!(folder = %shown, "scanning one folder again");
    if let Some(gone) = what_has_gone(disk, root, path) {
        info!(folder = %gone.display(), "it has gone, so taking it off the map");
        let mut tree = whole.read().clone();
        if let Some(node) = tree.folder_at(&gone) {
            tree.remove(node);
        }
        return Ok(Newer {
            tree,
            gone: Some(gone),
            unreadable: 0,
            has_trash: false,
        });
    }
    if let Some(reason) = disk.why_not_alone(root, path) {
        return Err(format!("can't scan {shown} by itself: {reason}"));
    }
    let unreadable = disk.scan(path, found).map_err(|error| {
        warn!("scan of one folder failed: {error}");
        error.to_string()
    })?;
    if found.is_stopped() {
        return Err(stopped().to_string());
    }
    if unreadable.iter().any(|unread| unread == path) {
        return Err(format!(
            "can't read all of {shown}, so the map is as it was"
        ));
    }
    let found = found.read();
    let whole = whole.read();
    let folder = whole.folder_at(path).and_then(|node| whole.folder(node));
    let tree = folder.and_then(|folder| whole.with_folder(folder, &found));
    let tree = tree.ok_or_else(|| format!("there is no room on the map for {shown}"))?;
    info!(folder = %shown, files = found.files(), took = ?start.elapsed(), "scanned one folder again");
    Ok(Newer {
        tree,
        gone: None,
        unreadable: unreadable.len(),
        has_trash: found.has_trash(),
    })
}
