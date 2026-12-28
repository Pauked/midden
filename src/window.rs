//! The window onto a scan: a row of buttons, the map, a list of the folder on
//! show, and a line about what is under the pointer.

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::{self, Sense, Ui, Vec2};

use crate::banner::Banner;
use crate::changes::Changes;
use crate::changes_list;
use crate::colour::{self, ColourBy};
use crate::details;
use crate::disk::{Disk, Space};
use crate::item_menu;
use crate::keys::Command;
use crate::layout::{self, Block, Content, Rect, Rest, Style};
use crate::list::{self, Click, List, Pointer};
use crate::map::{self, Emphasis, Screen};
use crate::neighbour::{self, Direction};
use crate::path_bar;
use crate::rest;
use crate::search::Search;
use crate::settings::{Listed, Settings};
use crate::size;
use crate::sort::Sort;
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
    Refresh,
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
    /// Shown across the window. Clicking it refreshes.
    pub banner: Option<Banner>,
    /// What is going on, at the bottom.
    pub progress: Option<String>,
    pub can_stop: bool,
    pub problem: Option<String>,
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

/// The blocks for one folder at one window size, kept until either changes or,
/// during a scan, for [`REDRAW_EVERY`].
struct LaidOut {
    folder: NodeId,
    shows_rest: bool,
    /// Of the search, if only what was found is shown.
    version: Option<u64>,
    area: Rect,
    style: Style,
    blocks: Vec<Block>,
    time: f64,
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

    /// What the list is of just now.
    fn listed(&self, settings: &Settings) -> Listed {
        match self.search.is_listed() {
            true => Listed::Found,
            false if settings.listed == Listed::Changes && self.changes.is_none() => Listed::Folder,
            false => settings.listed,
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

    pub fn obey(
        &mut self,
        ui: &Ui,
        tree: &Tree,
        command: Command,
        settings: &mut Settings,
    ) -> bool {
        if !settings.shows_list
            && let Some(direction) = direction(command)
        {
            self.step_on_map(tree, direction);
            self.is_by_keys = true;
            return true;
        }
        let (listed, sort) = (self.listed(settings), settings.sort);
        match command {
            // It would add things that can't be seen.
            Command::AddNext | Command::AddPrevious if !settings.shows_list => {}
            Command::SelectNext => self.step(ui, tree, (listed, sort), 1),
            Command::SelectPrevious => self.step(ui, tree, (listed, sort), -1),
            Command::AddNext => self.step_run(ui, tree, (listed, sort), 1),
            Command::AddPrevious => self.step_run(ui, tree, (listed, sort), -1),
            Command::OpenSelected | Command::Right => {
                if let Some(node) = list::marked(tree, &self.view, listed) {
                    self.view.open(tree, node);
                }
            }
            Command::Up | Command::Left => self.view.zoom_out(tree),
            Command::Top => self.view.zoom_full(tree),
            Command::Back if !self.view.back(tree) => return false,
            Command::Forward => self.view.forward(tree),
            Command::ToggleList => settings.shows_list = !settings.shows_list,
            Command::ToggleBiggest => {
                if listed == Listed::Found {
                    settings.listed = Listed::Folder;
                }
                self.search.list(false);
                settings.toggle_biggest();
            }
            Command::Find => {
                settings.shows_list = true;
                self.search.open();
            }
            Command::OnlyFound => self.search.toggle_only(),
            Command::ToggleWholeDisk => {
                settings.shows_whole_disk = !settings.shows_whole_disk;
            }
            Command::NextColours => settings.colour_by = settings.colour_by.next(),
            Command::CopyPath => {
                ui.ctx().copy_text(tree.paths_as_text(&self.targets(tree)));
            }
            Command::ToggleFavourite => {
                settings.toggle_favourite(&tree.path(self.view.folder()));
            }
            _ => {}
        }
        self.list.reveal_selected();
        self.is_by_keys = true;
        true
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

    fn step_on_map(&mut self, tree: &Tree, direction: Direction) {
        let folder = self.view.folder();
        let laid_out = self.laid_out.as_ref();
        // Another folder's blocks are there until this one is drawn.
        let Some(laid_out) = laid_out.filter(|laid_out| laid_out.folder == folder) else {
            return;
        };
        let from = self.view.selected();
        let next = neighbour::of(tree, &laid_out.blocks, folder, from, direction);
        if next.is_some() {
            self.view.select(next);
        }
    }

    fn step(&mut self, ui: &Ui, tree: &Tree, order: (Listed, Sort), steps: isize) {
        let next = self.after(ui, tree, order, steps);
        self.view.select(next);
    }

    fn step_run(&mut self, ui: &Ui, tree: &Tree, order: (Listed, Sort), steps: isize) {
        if let Some(next) = self.after(ui, tree, order, steps) {
            self.list.select_run(tree, &mut self.view, order.0, next);
        }
    }

    fn after(
        &mut self,
        ui: &Ui,
        tree: &Tree,
        order: (Listed, Sort),
        steps: isize,
    ) -> Option<NodeId> {
        let (listed, sort) = order;
        let of = list::Of {
            view: &self.view,
            listed,
            sort,
            is_scanning: self.is_scanning,
            search: &self.search,
            changes: self.changes.as_ref(),
        };
        self.list.step(ui, tree, of, steps)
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
        if let Some(folder) = path.inner.folder {
            self.view.show(tree, folder);
        }
        wish = wish.or(path.inner.wish);
        if let Some(banner) = &news.banner
            && banner.draw(ui)
        {
            wish = Some(Wish::Refresh);
        }
        let folder = self.view.folder();
        if self.search.draw(ui, tree, folder, &mut settings.searches) {
            wish = Some(Wish::HelpFinding);
        }
        self.let_go_of_unfound();
        let status = egui::Panel::bottom("status").show(ui, |ui| self.status(ui, tree, news));
        if status.inner {
            wish = Some(Wish::Stop);
        }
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

    fn click_row(&mut self, tree: &Tree, listed: Listed, click: Click, node: NodeId) {
        match click {
            Click::Toggle => self.view.selection.toggle(tree, node),
            Click::Run => self.list.select_run(tree, &mut self.view, listed, node),
            Click::Menu if self.view.selection.keeps(tree, node) => {}
            Click::Menu | Click::Plain => self.view.select(Some(node)),
        }
    }

    /// The same on the map, where there is no order for a run to go by.
    fn click_block(&mut self, tree: &Tree, click: Click, node: Option<NodeId>) {
        match (click, node) {
            (Click::Toggle | Click::Run, Some(node)) => self.view.selection.toggle(tree, node),
            // Just missed, which shouldn't lose the rest.
            (Click::Toggle | Click::Run, None) => {}
            (Click::Menu, Some(node)) if self.view.selection.keeps(tree, node) => {}
            (Click::Menu | Click::Plain, node) => self.view.select(node),
        }
        self.list.reveal_selected();
    }

    /// `true` if it is asked to stop.
    fn status(&self, ui: &mut Ui, tree: &Tree, news: &News) -> bool {
        let files = format!("{} files", size::count(tree.files()));
        let mut stops = false;
        ui.horizontal(|ui| {
            if let Some(problem) = &news.problem {
                ui.colored_label(ui.visuals().error_fg_color, problem);
                ui.separator();
            }
            if let Some(progress) = &news.progress {
                ui.label(progress);
                stops = news.can_stop && ui.small_button("Stop").clicked();
                ui.separator();
            }
            let is_several = self.view.selection.is_several();
            if is_several {
                let nodes = self.view.selection.outermost(tree);
                let bytes = nodes.iter().map(|&node| tree.size(node)).sum();
                let count = size::count(nodes.len() as u64);
                ui.strong(format!("{count} selected  ·  {}", size::format(bytes)));
                if self.hovered.is_some() || self.hovered_rest.is_some() {
                    ui.separator();
                }
            }
            let selected = self.view.selected().filter(|_| !is_several);
            let hovered = match selected {
                Some(_) if self.is_by_keys => None,
                _ => self.hovered,
            };
            if let Some(rest) = self.hovered_rest.filter(|_| !self.is_by_keys) {
                ui.label(rest::explain(rest));
            } else if let Some(node) = hovered.or(selected) {
                ui.label(describe(tree, node));
            } else if !self.is_scanning && !is_several {
                let mut parts = vec![files];
                if self.unreadable > 0 {
                    parts.push(format!(
                        "{} items could not be read",
                        size::count(self.unreadable as u64)
                    ));
                }
                if let Some(space) = news.space
                    && let missed = rest::not_found(tree, space, news.trashed)
                    && missed > 0
                {
                    parts.push(format!("{} not in this scan", size::format(missed)));
                }
                ui.label(parts.join(", "));
            }
        });
        stops
    }

    fn list(&mut self, ui: &mut Ui, tree: &Tree, settings: &mut Settings, news: &News) -> Pointer {
        if !settings.shows_list {
            return Pointer::default();
        }
        let panel = egui::Panel::right("list")
            .default_size(f32::from(settings.list_width))
            .size_range(140.0..=600.0)
            .show(ui, |ui| {
                if settings.shows_details_in_list {
                    details::above_list(ui, tree, self.in_question(), &news.name, news.now);
                }
                ui.horizontal_wrapped(|ui| {
                    let listed = self.listed(settings);
                    let tab =
                        |ui: &mut Ui, of, name| ui.selectable_label(listed == of, name).clicked();
                    let changes = self.changes.is_some();
                    for (of, name) in [
                        Some((Listed::Folder, "This Folder")),
                        Some((Listed::Biggest, "Biggest Files")),
                        changes.then_some((Listed::Changes, "Changes")),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        if tab(ui, of, name) {
                            settings.listed = of;
                            self.search.list(false);
                        }
                    }
                    if self.search.found().is_some() && tab(ui, Listed::Found, "Found") {
                        self.search.list(true);
                    }
                });
                if let Some(changes) = &self.changes
                    && self.listed(settings) == Listed::Changes
                {
                    changes_list::heading(ui, tree, self.view.folder(), changes, news);
                }
                let before = settings.sort;
                settings.sort.draw(ui);
                if settings.sort != before {
                    self.list.reveal_selected();
                }
                let of = list::Of {
                    view: &self.view,
                    listed: self.listed(settings),
                    sort: settings.sort,
                    is_scanning: self.is_scanning,
                    search: &self.search,
                    changes: self.changes.as_ref(),
                };
                self.list.draw(ui, tree, of, settings, news)
            });
        settings.list_width = panel.response.rect.width().round() as u16;
        panel.inner
    }

    fn map(&mut self, ui: &mut Ui, tree: &Tree, look: &Look<'_>) -> Option<Wish> {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let screen = Screen {
            origin: rect.min,
            pixels_per_point: ui.pixels_per_point(),
        };
        let line = screen.pixels_per_point.round().max(1.0);
        let area = Rect {
            x: 0,
            y: 0,
            // Leaves room for the last block's outline.
            w: (rect.width() * screen.pixels_per_point - line) as i32,
            h: (rect.height() * screen.pixels_per_point - line) as i32,
        };
        let style = Style::CLASSIC.scaled(screen.pixels_per_point);
        self.lay_out(tree, area, style, look.rests, ui.input(|input| input.time));
        let blocks = self
            .laid_out
            .as_ref()
            .map_or(&[][..], |laid_out| &laid_out.blocks);
        let painter = ui.painter_at(rect);
        let (selection, by) = (&self.view.selection, look.settings.colour_by);
        let emphasis = match (self.search.only(), self.search.found()) {
            (Some(found), _) => Emphasis::Only(found),
            (None, Some(found)) => Emphasis::Among(found),
            (None, None) => Emphasis::Everything,
        };
        map::paint(&painter, &screen, tree, blocks, selection, by, emphasis);
        if let Some(node) = look.pointed {
            map::paint_outline(&painter, &screen, blocks, node);
        }

        let under_pointer = response.hover_pos().and_then(|point| {
            let (x, y) = screen.pixel_at(point);
            Some(layout::block_at(blocks, x, y)?.content)
        });
        self.hovered_rest = match under_pointer {
            Some(Content::Rest(rest)) => Some(rest),
            _ => None,
        };
        let under_pointer = under_pointer.and_then(Content::node);
        let hovered = under_pointer.or(look.pointed);
        if std::mem::replace(&mut self.hovered, hovered) != hovered {
            // What is said about it was drawn before this was known.
            ui.ctx().request_repaint();
        }
        if let Some(node) = under_pointer
            && look.settings.shows_details
        {
            details::show(&response, tree, node, look.now);
        }
        let click = Click::of(&response);
        if let Some(click) = click {
            self.click_block(tree, click, under_pointer);
        }
        if response.double_clicked() && matches!(click, Some(Click::Plain)) {
            self.view.zoom_in(tree);
        }
        item_menu::show(&response, tree, &self.targets(tree), look.disk)
    }

    fn lay_out(&mut self, tree: &Tree, area: Rect, style: Style, rests: &[Rest], time: f64) {
        let folder = self.view.folder();
        let only = self.search.only();
        let version = only.map(|_| self.search.version());
        let is_current = self.laid_out.as_ref().is_some_and(|laid_out| {
            let is_due = laid_out.blocks.is_empty() || time - laid_out.time >= REDRAW_EVERY;
            laid_out.folder == folder
                && laid_out.shows_rest != rests.is_empty()
                && laid_out.version == version
                && laid_out.area == area
                && laid_out.style == style
                && !(self.is_scanning && is_due)
        });
        if !is_current {
            self.laid_out = Some(LaidOut {
                folder,
                shows_rest: !rests.is_empty(),
                area,
                style,
                blocks: match only {
                    Some(found) => layout::only_found(tree, folder, area, &style, found),
                    None => layout::whole_disk(tree, folder, area, &style, rests),
                },
                version,
                time,
            });
        }
    }
}

/// Where an arrow key points.
fn direction(command: Command) -> Option<Direction> {
    match command {
        Command::SelectNext => Some(Direction::Down),
        Command::SelectPrevious => Some(Direction::Up),
        Command::Left => Some(Direction::Left),
        Command::Right => Some(Direction::Right),
        _ => None,
    }
}

/// What the map is drawn from, besides the tree.
struct Look<'a> {
    /// The item under the pointer in the list.
    pointed: Option<NodeId>,
    rests: &'a [Rest],
    settings: &'a Settings,
    now: SystemTime,
    disk: &'static dyn Disk,
}

/// What the colours mean.
fn legend(ui: &mut Ui, by: ColourBy) {
    egui::Panel::bottom("legend").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (name, colour) in colour::legend(by) {
                let size = egui::vec2(12.0, 12.0);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(rect, 0.0, colour);
                ui.label(name);
                ui.add_space(8.0);
            }
        });
    });
}

fn describe(tree: &Tree, node: NodeId) -> String {
    let size = size::format(tree.size(node));
    format!("{}  ·  {size}", tree.path(node).display())
}
