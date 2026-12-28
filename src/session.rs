//! One folder's scan, wherever it comes from: the disk, or saved from last time.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::Ui;

use crate::banner::Banner;
use crate::cache::{Cache, Saved};
use crate::changes::Changes;
use crate::date;
use crate::disk::{Disk, Space};
use crate::keys::Command;
use crate::progress::Progress;
use crate::scan::ScanError;
use crate::settings::Settings;
use crate::size;
use crate::system::{self, MacDisk};
use crate::trash::Question;
use crate::tree::{NodeId, SharedTree, Tree};
use crate::window::{News, Window, Wish};
use crate::words;
use tracing::{debug, info, warn};

/// There can be thousands, mostly in the same few folders.
const MOST_UNREADABLE_LOGGED: usize = 50;

/// A running scan, which ends with what it could not read.
pub type Worker = JoinHandle<Result<Vec<PathBuf>, ScanError>>;

pub struct Session {
    root: PathBuf,
    name: String,
    cache: Cache,
    disk: &'static dyn Disk,
    tree: Arc<SharedTree>,
    window: Window,
    /// How full the drive was at the time, if a whole one was scanned.
    space: Option<Space>,
    work: Option<Work>,
    saving: Option<JoinHandle<std::io::Result<()>>>,
    /// Working out what has changed since the scan before.
    comparing: Option<JoinHandle<Changes>>,
    /// When the scan on show was made, once it is finished.
    scanned_at: Option<SystemTime>,
    is_saved_one: bool,
    problem: Option<String>,
    /// What was last done, until something else is.
    notice: Option<String>,
    /// Whether something should go to the Trash.
    question: Option<Question>,
    /// Bytes moved to the Trash since the scan on show.
    trashed: u64,
}

/// What is going on in the background.
enum Work {
    /// Adding to the tree on show.
    Scan(Progress, Worker),
    /// Reading a saved scan. `None` if it was no good.
    Load(JoinHandle<Option<(Saved, Option<Changes>)>>),
    /// Making a new tree to take the place of the one on show.
    Refresh(Progress, Arc<SharedTree>, Worker),
}

impl Work {
    fn is_finished(&self) -> bool {
        match self {
            Self::Scan(_, worker) | Self::Refresh(_, _, worker) => worker.is_finished(),
            Self::Load(loader) => loader.is_finished(),
        }
    }
}

/// Stops any scan, as nobody will see the rest of it.
impl Drop for Session {
    fn drop(&mut self) {
        self.tree.stop();
        if let Some(Work::Refresh(_, tree, _)) = &self.work {
            tree.stop();
        }
    }
}

impl Session {
    /// Shows the last scan of `root` if there is one, and scans it if not.
    #[must_use]
    pub fn open(root: PathBuf, cache: Cache, disk: &'static dyn Disk) -> Self {
        if cache.saved_at(&root).is_none() {
            info!(root = %root.display(), "no saved scan, so scanning");
            return Self::scan(root, cache, disk);
        }
        let loader = thread::spawn({
            let (root, cache) = (root.clone(), cache.clone());
            move || {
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
                saved.map(|saved| (saved, cache.load_changes(&root)))
            }
        });
        let tree = Arc::new(SharedTree::new(Tree::new(root)));
        Self::with(tree, Some(Work::Load(loader)), cache, disk)
    }

    fn scan(root: PathBuf, cache: Cache, disk: &'static dyn Disk) -> Self {
        let progress = Progress::start(disk.items(&root));
        let (tree, worker) = start_scan(disk, root);
        Self::with(tree, Some(Work::Scan(progress, worker)), cache, disk)
    }

    /// Shows a tree while `worker` adds to it.
    #[must_use]
    pub fn watching(tree: Arc<SharedTree>, worker: Worker) -> Self {
        let work = Work::Scan(Progress::start(None), worker);
        Self::with(tree, Some(work), Cache::default(), &MacDisk)
    }

    /// Shows a finished tree.
    #[must_use]
    pub fn showing(tree: Tree) -> Self {
        let tree = Arc::new(SharedTree::new(tree));
        Self::with(tree, None, Cache::default(), &MacDisk)
    }

    fn with(
        tree: Arc<SharedTree>,
        work: Option<Work>,
        cache: Cache,
        disk: &'static dyn Disk,
    ) -> Self {
        let is_scanning = matches!(work, Some(Work::Scan(..)));
        let (root, window) = {
            let tree = tree.lock();
            (tree.path(tree.root()), Window::new(&tree, is_scanning))
        };
        Self {
            name: disk.name(&root),
            space: disk.space(&root),
            root,
            disk,
            cache,
            tree,
            window,
            work,
            saving: None,
            comparing: None,
            scanned_at: None,
            is_saved_one: false,
            problem: None,
            notice: None,
            question: None,
            trashed: 0,
        }
    }

    /// Whether the map shows a whole drive, and not a folder.
    #[must_use]
    pub fn shows_a_drive(&self) -> bool {
        self.space.is_some() && self.window.is_at_top(&self.tree.read())
    }

    /// The drive or folder that was scanned.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The folder on show.
    #[must_use]
    pub fn folder(&self) -> PathBuf {
        self.tree.read().path(self.window.view.folder())
    }

    /// Whether the map is still to come or to change.
    #[must_use]
    pub fn is_scanning(&self) -> bool {
        self.work.is_some()
    }

    #[must_use]
    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    #[must_use]
    pub fn is_comparing(&self) -> bool {
        self.comparing.is_some()
    }

    /// Whether there is a scan or refresh to stop.
    #[must_use]
    pub fn can_stop(&self) -> bool {
        matches!(self.work, Some(Work::Scan(..) | Work::Refresh(..)))
    }

    /// Stops a refresh, and leaves the map as it was. `false` for a first scan,
    /// as there is nothing to go back to.
    pub fn stop_refresh(&mut self) -> bool {
        let Some(Work::Refresh(_, tree, _)) = &self.work else {
            return false;
        };
        tree.stop();
        self.work = None;
        let date = self
            .scanned_at
            .map(|time| date::format(time, self.disk.now()));
        self.notice = date.map(|date| format!("Stopped. This is still the scan from {date}"));
        true
    }

    /// Whether it is still looking for what was typed.
    #[must_use]
    pub fn is_searching(&self) -> bool {
        self.window.search.is_busy()
    }

    /// Whether something was searched for and the answer is on show.
    #[must_use]
    pub fn has_found(&self) -> bool {
        self.window.search.found().is_some()
    }

    /// Whether there is a box to search with.
    #[must_use]
    pub fn is_finding(&self) -> bool {
        self.window.search.is_open()
    }

    /// Puts the search away. `false` if there is none.
    pub fn close_search(&mut self) -> bool {
        self.window.search.close()
    }

    #[must_use]
    pub fn tree(&self) -> &SharedTree {
        &self.tree
    }

    /// Shows a folder that the scan has looked in. `false` if it has not: where
    /// another drive is, it only found an empty folder.
    pub fn show(&mut self, path: &Path) -> bool {
        if path.starts_with(&self.root) && !self.disk.is_same_drive(&self.root, path) {
            return false;
        }
        let tree = self.tree.read();
        let folder = tree.folder_at(path);
        if let Some(folder) = folder {
            self.window.view.show(&tree, folder);
        }
        folder.is_some()
    }

    /// Does what a shortcut asks. `false` if there is nowhere to go back to.
    pub fn obey(&mut self, ui: &Ui, command: Command, settings: &mut Settings) -> bool {
        debug!(?command, "asked for");
        self.problem = None;
        self.notice = None;
        if command == Command::Refresh {
            self.refresh();
            return true;
        }
        self.window.obey(ui, &self.tree.read(), command, settings)
    }

    /// What is selected, or else the folder on show.
    #[must_use]
    pub fn target(&self) -> PathBuf {
        self.tree.read().path(self.window.target())
    }

    /// Everything selected, or else the folder on show.
    #[must_use]
    pub fn targets(&self) -> Vec<PathBuf> {
        let tree = self.tree.read();
        let nodes = self.window.targets(&tree);
        nodes.iter().map(|&node| tree.path(node)).collect()
    }

    /// The file that is selected, if one is.
    #[must_use]
    pub fn selected_file(&self) -> Option<PathBuf> {
        let tree = self.tree.read();
        let selected = self.window.view.selected()?;
        (!tree.is_folder(selected)).then(|| tree.path(selected))
    }

    /// Says what went wrong, until something else is done.
    pub fn show_problem(&mut self, problem: String) {
        warn!("{problem}");
        self.problem = Some(problem);
    }

    /// Whether it is waiting for an answer.
    #[must_use]
    pub fn is_asking(&self) -> bool {
        self.question.is_some()
    }

    /// Asks before moving things to the Trash, or says why they can't be.
    pub fn ask_to_trash(&mut self, paths: &[PathBuf], home: &Path) {
        self.notice = None;
        self.problem = self.trash_problem(paths, home);
        if self.problem.is_none() {
            let tree = self.tree.read();
            let scanned = self
                .scanned_at
                .map(|time| date::format(time, self.disk.now()));
            let nodes: Vec<NodeId> = paths.iter().filter_map(|path| tree.node_at(path)).collect();
            self.question = Some(Question::new(&tree, &nodes, scanned.as_deref()));
        }
    }

    /// Why things on the map can't be moved to the Trash. One that can't be is
    /// enough to leave them all alone.
    #[must_use]
    pub fn trash_problem(&self, paths: &[PathBuf], home: &Path) -> Option<String> {
        if self.is_scanning() {
            return Some(format!(
                "nothing can be moved to the {} during a scan",
                words::trash()
            ));
        }
        let problem = paths
            .iter()
            .find_map(|path| self.problem_with(path, home))?;
        Some(match paths.len() {
            1 => problem,
            count => format!("{problem}. None of the {count} items was moved"),
        })
    }

    fn problem_with(&self, path: &Path, home: &Path) -> Option<String> {
        let shown = path.display();
        if let Some(reason) = system::refusal(path, &self.root, home) {
            return Some(format!(
                "can't move {shown} to the {}: {reason}",
                words::trash()
            ));
        }
        let tree = self.tree.read();
        let on_map = tree.node_at(path).map(|node| tree.is_folder(node));
        let on_disk = self.disk.is_folder(path);
        (on_map.is_none() || on_map != on_disk)
            .then(|| format!("{shown} has gone or changed since the scan, so was left alone"))
    }

    /// Takes things that are now in the Trash off the map.
    pub fn trashed(&mut self, paths: &[PathBuf]) {
        let mut tree = self.tree.lock();
        let nodes: Vec<NodeId> = paths.iter().filter_map(|path| tree.node_at(path)).collect();
        let name = match nodes[..] {
            [] => return,
            [node] => tree.name(node).to_string_lossy().into_owned(),
            _ => format!("{} items", nodes.len()),
        };
        let bytes: u64 = nodes.iter().map(|&node| tree.size(node)).sum();
        for node in nodes {
            info!(path = %tree.path(node).display(), bytes = tree.size(node), "moved to the Trash");
            tree.remove(node);
        }
        self.window.leave_out_gone(&tree);
        drop(tree);
        self.trashed += bytes;
        let trash = words::trash();
        self.notice = Some(format!(
            "Moved {name} to the {trash}. Empty the {trash} to get {} back",
            size::format(bytes)
        ));
        if let Some(time) = self.scanned_at {
            self.keep(time);
        }
    }

    /// Scans again, leaving the map as it is until that is done.
    pub fn refresh(&mut self) {
        if self.work.is_none() {
            info!(root = %self.root.display(), "refreshing");
            // There are probably about as many as last time.
            let progress = Progress::start(Some(self.tree.read().places() as u64));
            let (tree, worker) = start_scan(self.disk, self.root.clone());
            self.work = Some(Work::Refresh(progress, tree, worker));
            self.problem = None;
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, settings: &mut Settings) -> Option<Wish> {
        let news = self.news();
        let is_scanning = matches!(self.work, Some(Work::Scan(..)));
        self.window.search.update(ui, &self.tree, is_scanning);
        let wish = self.window.draw(ui, &self.tree.read(), settings, &news);
        let answer = self
            .question
            .as_ref()
            .and_then(|question| question.draw(ui));
        if let Some(answer) = answer {
            let question = self.question.take();
            let paths = question.map(|question| question.paths);
            return paths.filter(|_| answer).map(Wish::Trash);
        }
        if self.is_scanning() || self.is_saving() || self.is_comparing() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if wish == Some(Wish::Refresh) {
            self.refresh();
            return None;
        }
        wish
    }

    fn news(&self) -> News {
        let saved_at = self.scanned_at.filter(|_| self.is_saved_one);
        let banner = saved_at.map(|time| {
            let date = date::format(time, self.disk.now());
            match self.work {
                None => Banner::Old(date),
                Some(_) => Banner::Refreshing(date),
            }
        });
        let progress = self.work.as_ref().map(|work| match work {
            Work::Scan(progress, _) => progress.describe("Scanning", &self.tree.read()),
            Work::Load(_) => "Opening the saved scan".to_owned(),
            Work::Refresh(progress, tree, _) => progress.describe("Refreshing", &tree.read()),
        });
        let scanned = self
            .scanned_at
            .map(|time| format!("scanned {}", date::format(time, self.disk.now())));
        News {
            disk: self.disk,
            name: self.name.clone(),
            space: self.space,
            trashed: self.trashed,
            now: self.disk.now(),
            scanned: scanned.unwrap_or_default(),
            banner,
            can_stop: self.can_stop(),
            progress: progress.or_else(|| self.notice.clone()),
            problem: self.problem.clone(),
        }
    }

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
                self.save();
            }
            Some(Work::Load(loader)) => match loader.join().ok().flatten() {
                Some((saved, changes)) => {
                    self.replace_tree(Arc::new(SharedTree::new(saved.tree)), saved.unreadable);
                    self.scanned_at = Some(saved.time);
                    self.space = saved.space;
                    self.is_saved_one = true;
                    self.window.show_changes(changes);
                }
                None => *self = Self::scan(self.root.clone(), self.cache.clone(), self.disk),
            },
            Some(Work::Refresh(_, tree, worker)) => match result(worker) {
                Ok(unreadable) => {
                    let (old, since) = (Arc::clone(&self.tree), self.scanned_at);
                    self.replace_tree(tree, unreadable);
                    self.is_saved_one = false;
                    self.save();
                    self.compare(old, since);
                }
                Err(problem) => self.show_problem(problem),
            },
        }
        Ok(())
    }

    fn replace_tree(&mut self, tree: Arc<SharedTree>, unreadable: usize) {
        self.window = self
            .window
            .moved_to(&self.tree.read(), &tree.read(), unreadable);
        self.tree = tree;
    }

    /// Notes the time of a scan that has just finished, and saves it.
    fn save(&mut self) {
        let time = self.disk.now();
        self.scanned_at = Some(time);
        self.space = self.disk.space(&self.root);
        self.trashed = 0;
        self.keep(time);
    }

    /// Works out what has changed since the scan before, and saves that too.
    fn compare(&mut self, old: Arc<SharedTree>, since: Option<SystemTime>) {
        let (Some(since), Some(time)) = (since, self.scanned_at) else {
            return;
        };
        let (new, cache, root) = (
            Arc::clone(&self.tree),
            self.cache.clone(),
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
    fn keep(&mut self, time: SystemTime) {
        // Two at once would write the same file.
        if let Some(saving) = self.saving.take() {
            let _ = saving.join();
        }
        let (cache, tree) = (self.cache.clone(), Arc::clone(&self.tree));
        let (unreadable, space) = (self.window.unreadable(), self.space);
        self.saving = Some(thread::spawn(move || {
            let start = Instant::now();
            let saved = cache.save(&tree, unreadable, space, time);
            debug!(is_saved = saved.is_ok(), took = ?start.elapsed(), "saved the scan");
            saved
        }));
    }
}

fn start_scan(disk: &'static dyn Disk, root: PathBuf) -> (Arc<SharedTree>, Worker) {
    let tree = Arc::new(SharedTree::new(Tree::new(&root)));
    let worker = thread::spawn({
        let tree = Arc::clone(&tree);
        move || {
            let start = Instant::now();
            info!(root = %root.display(), "scan started");
            let result = disk.scan(&root, &tree);
            log_scan(&root, &tree, &result, start.elapsed());
            result
        }
    });
    (tree, worker)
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

/// How many things a finished scan could not read, or why it failed.
fn result(worker: Worker) -> Result<usize, String> {
    match worker.join() {
        Ok(Ok(unreadable)) => Ok(unreadable.len()),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err(stopped().to_string()),
    }
}

fn stopped() -> std::io::Error {
    std::io::Error::other("the work stopped unexpectedly")
}
