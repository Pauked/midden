//! The window onto a scan: a row of buttons, the map, a list of the folder on
//! show, and a line about what is under the pointer.

mod beside;
mod bottom;
mod commands;
mod on_map;

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::{self, Ui, Vec2};

use self::bottom::legend;
use self::on_map::{LaidOut, Look};
use crate::banner::{Banner, Clicked};
use crate::changes::Changes;
use crate::disk::{Disk, Space};
use crate::layout::Rest;
use crate::list::List;
use crate::parts::Parts;
use crate::path_bar;
use crate::problem::{self, Problem};
use crate::rest;
use crate::search::Search;
use crate::settings::Settings;
use crate::toolbar;
use crate::tree::{NodeId, Tree};
use crate::view::View;

/// Seconds between redrawings of the map and list during a scan. Things move as
/// sizes change, so more often is harder to follow.
pub const REDRAW_EVERY: f64 = 1.0;

/// What the buttons ask for that the window can't do itself.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    OpenAnother,
    GoToFolder,
    Find,
    About,
    HelpFinding,
    ScanHistory,
    Refresh,
    /// What went wrong has been read.
    CloseProblem,
    /// Only this folder.
    RefreshFolder(PathBuf),
    /// Stops the scan or refresh.
    Stop,
    Settings,
    Reveal(PathBuf),
    Open(PathBuf),
    /// The file, and the app.
    OpenWith(PathBuf, PathBuf),
    /// With an app still to be chosen.
    OpenWithOther(PathBuf),
    QuickLook(PathBuf),
    AskToTrash(Vec<PathBuf>),
    /// It has been agreed to.
    Trash(Vec<PathBuf>),
}

/// What to say besides what is on the map.
pub struct News {
    pub disk: &'static dyn Disk,
    /// How full the drive is, if a whole one was scanned.
    pub space: Option<Space>,
    /// Bytes moved to the Trash since the scan.
    pub trashed: u64,
    pub now: SystemTime,
    /// The drive or folder that was scanned, and when.
    pub name: String,
    pub scanned: String,
    /// The folders in it scanned again since.
    pub parts: Parts,
    /// How many seconds the last scan of it took.
    pub last_took: Option<f64>,
    /// Whether it is being scanned or opened now.
    pub is_working: bool,
    /// Shown across the window.
    pub banner: Option<Banner>,
    /// What was last done, at the bottom.
    pub notice: Option<String>,
    /// What went wrong, across the top.
    pub problem: Option<Problem>,
}

pub struct Window {
    pub view: View,
    is_scanning: bool,
    unreadable: usize,
    laid_out: Option<LaidOut>,
    list: List,
    pub search: Search,
    /// Since the scan before, if there was one.
    changes: Option<Changes>,
    /// The version of the search that the selection goes with.
    searched: u64,
    hovered: Option<NodeId>,
    hovered_rest: Option<Rest>,
    /// Whether the selection was last moved with the keyboard, so that the
    /// bottom line is about that and not what the pointer was left on.
    is_by_keys: bool,
}

impl Window {
    pub fn new(tree: &Tree, is_scanning: bool) -> Self {
        Self {
            view: View::new(tree),
            is_scanning,
            unreadable: 0,
            laid_out: None,
            list: List::default(),
            search: Search::default(),
            changes: None,
            searched: 0,
            hovered: None,
            hovered_rest: None,
            is_by_keys: false,
        }
    }

    /// A window onto a newer scan of the same folder, in the same place.
    #[must_use]
    pub fn moved_to(&mut self, old: &Tree, new: &Tree, unreadable: usize) -> Self {
        Self {
            view: self.view.moved_to(old, new),
            unreadable,
            search: self.search.moved(),
            ..Self::new(new, false)
        }
    }

    /// Draws everything once more, now that nothing will change.
    pub fn finish(&mut self, unreadable: usize) {
        self.is_scanning = false;
        self.unreadable = unreadable;
        self.laid_out = None;
        self.list.refresh();
        self.search.look_again();
    }

    pub fn show_changes(&mut self, changes: Option<Changes>) {
        self.changes = changes;
        self.list.refresh();
    }

    /// Lets go of what a new search leaves out, so that nothing can be done to it
    /// out of sight.
    fn let_go_of_unfound(&mut self) {
        let version = self.search.version();
        if std::mem::replace(&mut self.searched, version) == version {
            return;
        }
        if let Some(found) = self.search.found() {
            let selection = &self.view.selection;
            self.view.selection =
                selection.moved(|node| Some(node).filter(|&node| found.has(node)));
        }
    }

    #[must_use]
    pub fn unreadable(&self) -> usize {
        self.unreadable
    }

    /// Notices that something has been removed from the tree.
    pub fn leave_out_gone(&mut self, tree: &Tree) {
        self.view.leave_out_gone(tree);
        self.laid_out = None;
        self.list.refresh();
        self.search.look_again();
        self.hovered = None;
    }

    /// What is selected, or else the folder on show.
    pub fn target(&self) -> NodeId {
        self.view.selected().unwrap_or(self.view.folder())
    }

    /// Everything selected, or else the folder on show. Nothing that is inside
    /// something else selected.
    pub fn targets(&self, tree: &Tree) -> Vec<NodeId> {
        let nodes = self.view.selection.outermost(tree);
        match nodes.is_empty() {
            true => vec![self.view.folder()],
            false => nodes,
        }
    }

    /// What the pointer is on or the keys are at, or else the folder on show.
    fn in_question(&self) -> NodeId {
        let hovered = self.hovered.filter(|_| !self.is_by_keys);
        hovered.unwrap_or(self.target())
    }

    /// Whether the map shows everything that was scanned.
    pub fn is_at_top(&self, tree: &Tree) -> bool {
        self.view.folder() == tree.root()
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        tree: &Tree,
        settings: &mut Settings,
        news: &News,
    ) -> Option<Wish> {
        if ui.input(|input| input.pointer.delta() != Vec2::ZERO) {
            self.is_by_keys = false;
        }
        let has_free_space =
            news.space.is_some() && self.is_at_top(tree) && self.search.only().is_none();
        let mut wish = egui::Panel::top("buttons")
            .show(ui, |ui| {
                let is_finding = self.search.is_open();
                toolbar::draw(
                    ui,
                    tree,
                    &mut self.view,
                    settings,
                    has_free_space,
                    is_finding,
                )
            })
            .inner;
        if wish == Some(Wish::Find) {
            wish = None;
            if !self.search.close() {
                settings.shows_list = true;
                self.search.open();
            }
        }
        let folder = self.view.folder();
        let path = egui::Panel::top("path").show(ui, |ui| path_bar::draw(ui, tree, folder, news));
        if let Some(picked) = path.inner.folder {
            match picked == folder {
                true => self.view.select(None),
                false => self.view.show(tree, picked),
            }
        }
        wish = wish.or(path.inner.wish);
        if let Some(problem) = &news.problem {
            match problem.draw(ui, !news.is_working) {
                Some(problem::Clicked::Close) => wish = Some(Wish::CloseProblem),
                Some(problem::Clicked::Scan(folder)) => wish = Some(Wish::RefreshFolder(folder)),
                None => {}
            }
        }
        // The problem takes its place, so that the map moves as little as it can.
        let is_hidden =
            |banner: &&Banner| news.problem.is_some() && matches!(banner, Banner::Old(_));
        let banner = news.banner.as_ref().filter(|banner| !is_hidden(banner));
        match banner.and_then(|banner| banner.draw(ui)) {
            Some(Clicked::Refresh) => wish = Some(Wish::Refresh),
            Some(Clicked::Stop) => wish = Some(Wish::Stop),
            None => {}
        }
        let folder = self.view.folder();
        if self.search.draw(ui, tree, folder, &mut settings.searches) {
            wish = Some(Wish::HelpFinding);
        }
        self.let_go_of_unfound();
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui, tree, news));
        legend(ui, settings.colour_by);
        let in_list = self.list(ui, tree, settings, news);
        let rests = match news.space {
            Some(space) if settings.shows_whole_disk && has_free_space => {
                rest::of_drive(tree, space, self.is_scanning, news.trashed)
            }
            _ => Vec::new(),
        };
        let on_map = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let look = Look {
                    pointed: in_list.on,
                    rests: &rests,
                    settings,
                    now: news.now,
                    disk: news.disk,
                    is_working: news.is_working,
                };
                self.map(ui, tree, &look)
            });
        if let (Some(click), Some(node)) = (in_list.click, in_list.on) {
            self.click_row(tree, self.listed(settings), click, node);
        }
        if in_list.double_clicked
            && let Some(node) = in_list.on
        {
            self.view.open(tree, node);
        }
        wish.or(in_list.wish).or(on_map.inner)
    }
}
