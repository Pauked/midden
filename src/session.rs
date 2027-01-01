//! One folder's scan, wherever it comes from: the disk, or saved from last time.

mod folder;
mod missing;
mod trashing;
mod work;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use eframe::egui::Ui;
use tracing::{debug, info, warn};

pub use self::work::Worker;
use self::work::{Work, start_loading, start_scan};
use crate::banner::{Banner, Working};
use crate::cache::Cache;
use crate::changes::Changes;
use crate::date;
use crate::disk::{Disk, Space};
use crate::keys::Command;
use crate::parts::Parts;
use crate::problem::Problem;
use crate::progress::Progress;
use crate::records::{self, Records};
use crate::settings::Settings;
use crate::system::MacDisk;
use crate::trash::Question;
use crate::tree::{SharedTree, Tree};
use crate::window::{News, Window, Wish};

/// Where a session keeps what it finds. The default keeps nothing, for tests.
#[derive(Debug, Clone, Default)]
pub struct Kept {
    /// The latest scan of each folder.
    pub scans: Cache,
    /// When every scan was, and what it came to.
    pub records: Records,
}

pub struct Session {
    root: PathBuf,
    name: String,
    kept: Kept,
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
    /// The folders scanned again since then.
    parts: Parts,
    /// How many seconds the last scan of this folder took.
    last_took: Option<f64>,
    is_saved_one: bool,
    problem: Option<Problem>,
    /// What was last done, until something else is.
    notice: Option<String>,
    /// Whether something should go to the Trash.
    question: Option<Question>,
    /// Bytes moved to the Trash since the scan on show.
    trashed: u64,
}

/// Stops any scan, as nobody will see the rest of it.
impl Drop for Session {
    fn drop(&mut self) {
        self.tree.stop();
        if let Some(tree) = self.work.as_ref().and_then(Work::unseen) {
            tree.stop();
        }
    }
}

impl Session {
    /// Shows the last scan of `root` if there is one, and scans it if not.
    #[must_use]
    pub fn open(root: PathBuf, kept: Kept, disk: &'static dyn Disk) -> Self {
        if kept.scans.saved_at(&root).is_none() {
            info!(root = %root.display(), "no saved scan, so scanning");
            return Self::scan(root, kept, disk);
        }
        let loader = start_loading(root.clone(), kept.scans.clone());
        let tree = Arc::new(SharedTree::new(Tree::new(root)));
        Self::with(tree, Some(Work::Load(loader)), kept, disk)
    }

    /// Scans `root`, even if there is a saved scan, which the new one replaces
    /// when it ends.
    #[must_use]
    pub fn scan(root: PathBuf, kept: Kept, disk: &'static dyn Disk) -> Self {
        let progress = Progress::start(disk.items(&root));
        let (tree, worker) = start_scan(disk, root, kept.records.clone());
        Self::with(tree, Some(Work::Scan(progress, worker)), kept, disk)
    }

    /// Shows a tree while `worker` adds to it.
    #[must_use]
    pub fn watching(tree: Arc<SharedTree>, worker: Worker) -> Self {
        let work = Work::Scan(Progress::start(None), worker);
        Self::with(tree, Some(work), Kept::default(), &MacDisk)
    }

    /// Shows a finished tree.
    #[must_use]
    pub fn showing(tree: Tree) -> Self {
        let tree = Arc::new(SharedTree::new(tree));
        Self::with(tree, None, Kept::default(), &MacDisk)
    }

    fn with(
        tree: Arc<SharedTree>,
        work: Option<Work>,
        kept: Kept,
        disk: &'static dyn Disk,
    ) -> Self {
        let is_scanning = matches!(work, Some(Work::Scan(..)));
        let (root, window) = {
            let tree = tree.lock();
            (tree.path(tree.root()), Window::new(&tree, is_scanning))
        };
        let last_took = last_took(&kept.records, &root);
        Self {
            last_took,
            name: disk.name(&root),
            space: disk.space(&root),
            root,
            disk,
            kept,
            tree,
            window,
            work,
            saving: None,
            comparing: None,
            scanned_at: None,
            parts: Parts::default(),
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

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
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
        matches!(&self.work, Some(work) if !matches!(work, Work::Load(_)))
    }

    /// Stops a refresh, and leaves the map as it was. `false` for a first scan,
    /// as there is nothing to go back to.
    pub fn stop_refresh(&mut self) -> bool {
        let Some(tree) = self.work.as_ref().and_then(Work::unseen) else {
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

    /// Forgets what last went wrong, as something else has been done.
    pub fn clear_problem(&mut self) {
        self.problem = None;
    }

    /// Whether what is selected could have a preview: a file, or a folder that
    /// may be shown as one. Only its name is gone by, as menus ask all the time.
    #[must_use]
    pub fn may_preview(&self) -> bool {
        let tree = self.tree.read();
        let target = self.window.target();
        !tree.is_folder(target) || Path::new(tree.name(target)).extension().is_some()
    }

    /// Says what went wrong, until something else is done.
    pub fn show_problem(&mut self, problem: impl Into<Problem>) {
        let problem = problem.into();
        warn!("{}", problem.text);
        self.problem = Some(problem);
    }

    /// Scans again, leaving the map as it is until that is done.
    pub fn refresh(&mut self) {
        if self.work.is_none() {
            info!(root = %self.root.display(), "refreshing");
            // There are probably about as many as last time.
            let progress = Progress::start(Some(self.tree.read().places() as u64));
            let records = self.kept.records.clone();
            let (tree, worker) = start_scan(self.disk, self.root.clone(), records);
            self.work = Some(Work::Refresh(progress, tree, worker));
            self.problem = None;
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, settings: &mut Settings) -> Option<Wish> {
        let news = self.news();
        let is_scanning = matches!(self.work, Some(Work::Scan(..)));
        self.window.search.update(ui, &self.tree, is_scanning);
        let folder = self.window.view.folder();
        let wish = self.window.draw(ui, &self.tree.read(), settings, &news);
        if self.window.view.folder() != folder {
            self.problem = None;
        }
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
        match wish {
            Some(Wish::Refresh) => self.refresh(),
            Some(Wish::CloseProblem) => self.problem = None,
            Some(Wish::RefreshFolder(path)) => self.refresh_folder(path),
            wish => return wish,
        }
        None
    }

    fn news(&self) -> News {
        let date = |time| date::format(time, self.disk.now());
        let scanned = self
            .scanned_at
            .map(|time| format!("scanned {}", date(time)));
        News {
            disk: self.disk,
            name: self.name.clone(),
            space: self.space,
            trashed: self.trashed,
            now: self.disk.now(),
            scanned: scanned.unwrap_or_default(),
            parts: self.parts.clone(),
            last_took: self.last_took,
            is_working: self.work.is_some(),
            banner: self.banner(),
            notice: self.notice.clone(),
            problem: self.problem.clone(),
        }
    }

    /// How the work is going, or that the map is from a saved scan.
    fn banner(&self) -> Option<Banner> {
        let date = |time| date::format(time, self.disk.now());
        let describe = |doing: &str, progress: &Progress, tree: &Tree| Working {
            text: progress.describe(doing, tree),
            done: progress.share(tree),
            can_stop: true,
        };
        let refreshing = |doing: &str, progress: &Progress, tree: &SharedTree| {
            let mut working = describe(doing, progress, &tree.read());
            if let Some(time) = self.scanned_at {
                let still = format!(". Still showing the scan from {}", date(time));
                working.text.push_str(&still);
            }
            working
        };
        let working = match &self.work {
            None => {
                let saved_at = self.scanned_at.filter(|_| self.is_saved_one);
                return saved_at.map(|time| Banner::Old(date(time)));
            }
            Some(Work::Load(_)) => Working {
                text: "Opening the saved scan".to_owned(),
                done: None,
                can_stop: false,
            },
            Some(Work::Scan(progress, _)) => describe("Scanning", progress, &self.tree.read()),
            Some(Work::Refresh(progress, tree, _)) => refreshing("Refreshing", progress, tree),
            Some(Work::Folder(scan)) => {
                let doing = format!("Refreshing {}", scan.name());
                refreshing(&doing, &scan.progress, &scan.found)
            }
        };
        Some(Banner::Working(working))
    }
}

/// Not known if the history was cleared, or can't be read.
fn last_took(records: &Records, root: &Path) -> Option<f64> {
    let records = records.load().ok()?;
    records::last_took(&records, root)
}
