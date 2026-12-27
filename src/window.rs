//! The window onto a scan: a row of buttons, the map, a list of the folder on
//! show, and a line about what is under the pointer.

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Ui};

use crate::colour::{self, ColourBy};
use crate::details;
use crate::disk::Space;
use crate::item_menu;
use crate::keys::Command;
use crate::layout::{self, Block, Content, Rect, Rest, Style};
use crate::list::{self, List, Pointer};
use crate::map::{self, Screen};
use crate::path_bar;
use crate::rest;
use crate::settings::Settings;
use crate::size;
use crate::tree::{NodeId, Tree};
use crate::view::View;

/// Seconds between redrawings of the map and list during a scan. Things move as
/// sizes change, so more often is harder to follow.
pub const REDRAW_EVERY: f64 = 1.0;
const BANNER: Color32 = Color32::from_rgb(255, 191, 71);

/// What the buttons ask for that the window can't do itself.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    OpenAnother,
    GoToFolder,
    About,
    Refresh,
    Settings,
    Reveal(PathBuf),
    AskToTrash(PathBuf),
    /// It has been agreed to.
    Trash(PathBuf),
}

/// What to say besides what is on the map.
pub struct News {
    /// How full the drive is, if a whole one was scanned.
    pub space: Option<Space>,
    /// Bytes moved to the Trash since the scan.
    pub trashed: u64,
    pub now: SystemTime,
    /// The drive or folder that was scanned, and when.
    pub name: String,
    pub scanned: String,
    /// Shown across the window. Clicking it refreshes.
    pub banner: Option<String>,
    /// What is going on, at the bottom.
    pub progress: Option<String>,
    pub problem: Option<String>,
}

pub struct Window {
    pub view: View,
    is_scanning: bool,
    unreadable: usize,
    laid_out: Option<LaidOut>,
    list: List,
    hovered: Option<NodeId>,
    hovered_rest: Option<Rest>,
}

/// The blocks for one folder at one window size, kept until either changes or,
/// during a scan, for [`REDRAW_EVERY`].
struct LaidOut {
    folder: NodeId,
    shows_rest: bool,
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
            hovered: None,
            hovered_rest: None,
        }
    }

    /// A window onto a newer scan of the same folder, in the same place.
    #[must_use]
    pub fn moved_to(&self, old: &Tree, new: &Tree, unreadable: usize) -> Self {
        Self {
            view: self.view.moved_to(old, new),
            unreadable,
            ..Self::new(new, false)
        }
    }

    /// Draws everything once more, now that nothing will change.
    pub fn finish(&mut self, unreadable: usize) {
        self.is_scanning = false;
        self.unreadable = unreadable;
        self.laid_out = None;
        self.list.refresh();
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
        self.hovered = None;
    }

    pub fn obey(
        &mut self,
        ui: &Ui,
        tree: &Tree,
        command: Command,
        settings: &mut Settings,
    ) -> bool {
        match command {
            Command::SelectNext => self.step(ui, tree, 1),
            Command::SelectPrevious => self.step(ui, tree, -1),
            Command::OpenSelected => {
                self.view.select(list::marked(tree, &self.view));
                self.view.zoom_in(tree);
            }
            Command::Up => self.view.zoom_out(tree),
            Command::Top => self.view.zoom_full(tree),
            Command::Back if !self.view.back(tree) => return false,
            Command::Forward => self.view.forward(tree),
            Command::ToggleList => settings.shows_list = !settings.shows_list,
            Command::ToggleWholeDisk => {
                settings.shows_whole_disk = !settings.shows_whole_disk;
            }
            Command::NextColours => settings.colour_by = settings.colour_by.next(),
            Command::CopyPath => {
                let path = tree.path(self.target());
                ui.ctx().copy_text(path.display().to_string());
            }
            Command::ToggleFavourite => {
                settings.toggle_favourite(&tree.path(self.view.folder()));
            }
            _ => {}
        }
        self.list.reveal_selected();
        true
    }

    /// What is selected, or else the folder on show.
    pub fn target(&self) -> NodeId {
        self.view.selected().unwrap_or(self.view.folder())
    }

    /// Whether the map shows everything that was scanned.
    pub fn is_at_top(&self, tree: &Tree) -> bool {
        self.view.folder() == tree.root()
    }

    fn step(&mut self, ui: &Ui, tree: &Tree, steps: isize) {
        let next = self
            .list
            .step(ui, tree, &self.view, self.is_scanning, steps);
        self.view.select(next);
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        tree: &Tree,
        settings: &mut Settings,
        news: &News,
    ) -> Option<Wish> {
        let mut wish = egui::Panel::top("buttons")
            .show(ui, |ui| self.buttons(ui, tree, settings, news))
            .inner;
        let folder = self.view.folder();
        let path = egui::Panel::top("path").show(ui, |ui| {
            path_bar::draw(ui, tree, folder, &news.name, &news.scanned)
        });
        if let Some(folder) = path.inner.folder {
            self.view.show(tree, folder);
        }
        wish = wish.or(path.inner.wish);
        if let Some(text) = &news.banner
            && banner(ui, text)
        {
            wish = Some(Wish::Refresh);
        }
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui, tree, news));
        legend(ui, settings.colour_by);
        let in_list = self.list(ui, tree, settings, news.now);
        let rests = match news.space {
            Some(space) if settings.shows_whole_disk && self.is_at_top(tree) => {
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
                };
                self.map(ui, tree, &look)
            });
        if in_list.clicked {
            self.view.select(in_list.on);
        }
        if in_list.double_clicked {
            self.view.zoom_in(tree);
        }
        wish.or(in_list.wish).or(on_map.inner)
    }

    fn buttons(
        &mut self,
        ui: &mut Ui,
        tree: &Tree,
        settings: &mut Settings,
        news: &News,
    ) -> Option<Wish> {
        let mut wish = None;
        ui.horizontal(|ui| {
            if ui.button("Open").clicked() {
                wish = Some(Wish::OpenAnother);
            }
            if ui.button("Go to Folder").clicked() {
                wish = Some(Wish::GoToFolder);
            }
            ui.separator();
            let mut button = |label, enabled| ui.add_enabled(enabled, egui::Button::new(label));
            if button("Zoom In", self.view.can_zoom_in(tree)).clicked() {
                self.view.zoom_in(tree);
            }
            if button("Zoom Out", self.view.can_zoom_out(tree)).clicked() {
                self.view.zoom_out(tree);
            }
            if button("Zoom Full", self.view.can_zoom_out(tree)).clicked() {
                self.view.zoom_full(tree);
            }
            ui.toggle_value(&mut settings.shows_list, "List");
            let has_rest = news.space.is_some() && self.is_at_top(tree);
            ui.add_enabled_ui(has_rest, |ui| {
                ui.toggle_value(&mut settings.shows_whole_disk, "Free Space");
            });
            let path = tree.path(self.view.folder());
            let mut is_favourite = settings.is_favourite(&path);
            if ui.toggle_value(&mut is_favourite, "Favourite").clicked() {
                settings.toggle_favourite(&path);
            }
            if ui.button("Settings").clicked() {
                wish = Some(Wish::Settings);
            }
            if ui.button("About").clicked() {
                wish = Some(Wish::About);
            }
        });
        wish
    }

    fn status(&self, ui: &mut Ui, tree: &Tree, news: &News) {
        let files = format!("{} files", size::count(tree.files()));
        ui.horizontal(|ui| {
            if let Some(problem) = &news.problem {
                ui.colored_label(ui.visuals().error_fg_color, problem);
                ui.separator();
            }
            if let Some(progress) = &news.progress {
                ui.label(progress);
                ui.separator();
            }
            if let Some(rest) = self.hovered_rest {
                ui.label(rest::explain(rest));
            } else if let Some(node) = self.hovered.or(self.view.selected()) {
                ui.label(describe(tree, node));
            } else if !self.is_scanning {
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
    }

    fn list(
        &mut self,
        ui: &mut Ui,
        tree: &Tree,
        settings: &mut Settings,
        now: SystemTime,
    ) -> Pointer {
        if !settings.shows_list {
            return Pointer::default();
        }
        let panel = egui::Panel::right("list")
            .default_size(f32::from(settings.list_width))
            .size_range(140.0..=600.0)
            .show(ui, |ui| {
                self.list
                    .draw(ui, tree, &self.view, self.is_scanning, settings, now)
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
        let (selected, by) = (self.view.selected(), look.settings.colour_by);
        map::paint(&painter, &screen, tree, blocks, selected, by);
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
        self.hovered = under_pointer.or(look.pointed);
        if let Some(node) = under_pointer
            && look.settings.shows_details
        {
            details::show(&response, tree, node, look.now);
        }
        if response.clicked() || response.secondary_clicked() {
            self.view.select(under_pointer);
            self.list.reveal_selected();
        }
        if response.double_clicked() {
            self.view.zoom_in(tree);
        }
        item_menu::show(&response, || tree.path(self.target()))
    }

    fn lay_out(&mut self, tree: &Tree, area: Rect, style: Style, rests: &[Rest], time: f64) {
        let folder = self.view.folder();
        let is_current = self.laid_out.as_ref().is_some_and(|laid_out| {
            let is_due = laid_out.blocks.is_empty() || time - laid_out.time >= REDRAW_EVERY;
            laid_out.folder == folder
                && laid_out.shows_rest != rests.is_empty()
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
                blocks: layout::whole_disk(tree, folder, area, &style, rests),
                time,
            });
        }
    }
}

/// What the map is drawn from, besides the tree.
struct Look<'a> {
    /// The item under the pointer in the list.
    pointed: Option<NodeId>,
    rests: &'a [Rest],
    settings: &'a Settings,
    now: SystemTime,
}

/// What the colours mean, if they need explaining.
fn legend(ui: &mut Ui, by: ColourBy) {
    let legend = colour::legend(by);
    if legend.is_empty() {
        return;
    }
    egui::Panel::bottom("legend").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (name, colour) in legend {
                let size = egui::vec2(12.0, 12.0);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(rect, 0.0, colour);
                ui.label(name);
                ui.add_space(8.0);
            }
        });
    });
}

/// A strip across the window, all of it a button.
fn banner(ui: &mut Ui, text: &str) -> bool {
    egui::Panel::top("banner")
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            let text = RichText::new(text).color(Color32::BLACK);
            let button = egui::Button::new(text)
                .fill(BANNER)
                .corner_radius(CornerRadius::ZERO)
                .min_size(egui::vec2(ui.available_width(), 24.0));
            ui.add(button).clicked()
        })
        .inner
}

/// How much a scan has found so far.
pub fn found(doing: &str, tree: &Tree) -> String {
    let size = size::format(tree.size(tree.root()));
    format!("{doing}: {} files, {size}", size::count(tree.files()))
}

fn describe(tree: &Tree, node: NodeId) -> String {
    let size = size::format(tree.size(node));
    format!("{}  ·  {size}", tree.path(node).display())
}
