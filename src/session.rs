//! One folder's scan, wherever it comes from: the disk, or saved from last time.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

use eframe::egui::Ui;
use jiff::ZonedDateTime;

use crate::cache::{Cache, Saved};
use crate::disk::{Disk, MacDisk, Space};
use crate::keys::Command;
use crate::scan::ScanError;
use crate::settings::Settings;
use crate::tree::{SharedTree, Tree};
use crate::window::{self, News, Window, Wish};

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
    /// When the scan on show was made, once it is finished.
    scanned_at: Option<SystemTime>,
    is_saved_one: bool,
    problem: Option<String>,
}

/// What is going on in the background.
enum Work {
    /// Adding to the tree on show.
    Scan(Worker),
    /// Reading a saved scan. `None` if it was no good.
    Load(JoinHandle<Option<Saved>>),
    /// Making a new tree to take the place of the one on show.
    Refresh(Arc<SharedTree>, Worker),
}

impl Work {
    fn is_finished(&self) -> bool {
        match self {
            Self::Scan(worker) | Self::Refresh(_, worker) => worker.is_finished(),
            Self::Load(loader) => loader.is_finished(),
        }
    }
}

/// Stops any scan, as nobody will see the rest of it.
impl Drop for Session {
    fn drop(&mut self) {
        self.tree.stop();
        if let Some(Work::Refresh(tree, _)) = &self.work {
            tree.stop();
        }
    }
}

impl Session {
    /// Shows the last scan of `root` if there is one, and scans it if not.
    #[must_use]
    pub fn open(root: PathBuf, cache: Cache, disk: &'static dyn Disk) -> Self {
        if cache.saved_at(&root).is_none() {
            return Self::scan(root, cache, disk);
        }
        let loader = thread::spawn({
            let (root, cache) = (root.clone(), cache.clone());
            move || cache.load(&root)
        });
        let tree = Arc::new(SharedTree::new(Tree::new(root)));
        Self::with(tree, Some(Work::Load(loader)), cache, disk)
    }

    fn scan(root: PathBuf, cache: Cache, disk: &'static dyn Disk) -> Self {
        let (tree, worker) = start_scan(disk, root);
        Self::with(tree, Some(Work::Scan(worker)), cache, disk)
    }

    /// Shows a tree while `worker` adds to it.
    #[must_use]
    pub fn watching(tree: Arc<SharedTree>, worker: Worker) -> Self {
        Self::with(tree, Some(Work::Scan(worker)), Cache::default(), &MacDisk)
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
        let is_scanning = matches!(work, Some(Work::Scan(_)));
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
            scanned_at: None,
            is_saved_one: false,
            problem: None,
        }
    }

    /// The drive or folder that was scanned.
    /// Whether the map shows a whole drive, and not a folder.
    #[must_use]
    pub fn shows_a_drive(&self) -> bool {
        self.space.is_some() && self.window.is_at_top(&self.tree.lock())
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The folder on show.
    #[must_use]
    pub fn folder(&self) -> PathBuf {
        self.tree.lock().path(self.window.view.folder())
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
    pub fn tree(&self) -> &SharedTree {
        &self.tree
    }

    /// Shows a folder that the scan has found. `false` if it has not.
    pub fn show(&mut self, path: &Path) -> bool {
        let tree = self.tree.lock();
        let folder = tree.folder_at(path);
        if let Some(folder) = folder {
            self.window.view.show(&tree, folder);
        }
        folder.is_some()
    }

    /// Does what a shortcut asks. `false` if there is nowhere to go back to.
    pub fn obey(&mut self, ui: &Ui, command: Command, settings: &mut Settings) -> bool {
        self.problem = None;
        if command == Command::Refresh {
            self.refresh();
            return true;
        }
        self.window.obey(ui, &self.tree.lock(), command, settings)
    }

    /// What is selected, or else the folder on show.
    #[must_use]
    pub fn target(&self) -> PathBuf {
        self.tree.lock().path(self.window.target())
    }

    /// Says what went wrong, until something else is done.
    pub fn show_problem(&mut self, problem: String) {
        self.problem = Some(problem);
    }

    /// Scans again, leaving the map as it is until that is done.
    pub fn refresh(&mut self) {
        if self.work.is_none() {
            let (tree, worker) = start_scan(self.disk, self.root.clone());
            self.work = Some(Work::Refresh(tree, worker));
            self.problem = None;
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, settings: &mut Settings) -> Option<Wish> {
        let news = self.news();
        let wish = self.window.draw(ui, &self.tree.lock(), settings, &news);
        if self.is_scanning() || self.is_saving() {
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
            let next = match self.work {
                None => "Click to refresh.",
                Some(_) => "Refreshing now.",
            };
            format!(
                "Showing a saved scan from {}. {next}",
                date(time, self.disk.now())
            )
        });
        let progress = self.work.as_ref().map(|work| match work {
            Work::Scan(_) => window::found("Scanning", &self.tree.lock()),
            Work::Load(_) => "Opening the saved scan".to_owned(),
            Work::Refresh(tree, _) => window::found("Refreshing", &tree.lock()),
        });
        let scanned = self
            .scanned_at
            .map(|time| format!("scanned {}", date(time, self.disk.now())));
        News {
            name: self.name.clone(),
            space: self.space,
            scanned: scanned.unwrap_or_default(),
            banner,
            progress,
            problem: self.problem.clone(),
        }
    }

    /// Notices when work in the background ends. The error is why there is
    /// nothing to show.
    pub fn finish_work(&mut self) -> Result<(), String> {
        if let Some(saving) = self.saving.take_if(|saving| saving.is_finished())
            && let Err(error) = saving.join().unwrap_or_else(|_| Err(stopped()))
        {
            self.problem = Some(format!("can't save this scan: {error}"));
        }
        match self.work.take_if(|work| work.is_finished()) {
            None => {}
            Some(Work::Scan(worker)) => {
                let unreadable = result(worker)?;
                self.window.finish(unreadable);
                self.save(unreadable);
            }
            Some(Work::Load(loader)) => match loader.join().ok().flatten() {
                Some(saved) => {
                    self.replace_tree(Arc::new(SharedTree::new(saved.tree)), saved.unreadable);
                    self.scanned_at = Some(saved.time);
                    self.space = saved.space;
                    self.is_saved_one = true;
                }
                None => *self = Self::scan(self.root.clone(), self.cache.clone(), self.disk),
            },
            Some(Work::Refresh(tree, worker)) => match result(worker) {
                Ok(unreadable) => {
                    self.replace_tree(tree, unreadable);
                    self.is_saved_one = false;
                    self.save(unreadable);
                }
                Err(problem) => self.problem = Some(problem),
            },
        }
        Ok(())
    }

    fn replace_tree(&mut self, tree: Arc<SharedTree>, unreadable: usize) {
        self.window = self
            .window
            .moved_to(&self.tree.lock(), &tree.lock(), unreadable);
        self.tree = tree;
    }

    /// Notes the time of a scan that has just finished, and saves it.
    fn save(&mut self, unreadable: usize) {
        let (cache, tree) = (self.cache.clone(), Arc::clone(&self.tree));
        let time = self.disk.now();
        let space = self.disk.space(&self.root);
        self.scanned_at = Some(time);
        self.space = space;
        self.saving = Some(thread::spawn(move || {
            cache.save(&tree, unreadable, space, time)
        }));
    }
}

fn start_scan(disk: &'static dyn Disk, root: PathBuf) -> (Arc<SharedTree>, Worker) {
    let tree = Arc::new(SharedTree::new(Tree::new(&root)));
    let worker = thread::spawn({
        let tree = Arc::clone(&tree);
        move || disk.scan(&root, &tree)
    });
    (tree, worker)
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

/// `27 December, 14:10`, with the year if it is not the same as `now`.
#[must_use]
pub fn date(time: SystemTime, now: SystemTime) -> String {
    let local = |time| ZonedDateTime::try_from(time).ok();
    // Only a damaged file could be dated beyond the year 9999.
    let (Some(time), Some(now)) = (local(time), local(now)) else {
        return "an unknown date".to_owned();
    };
    let format = if time.year() == now.year() {
        "%-d %B, %H:%M"
    } else {
        "%-d %B %Y, %H:%M"
    };
    time.strftime(format).to_string()
}
