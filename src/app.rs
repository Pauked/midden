//! The window: a row of buttons, the map, a list of the folder on show, and a
//! line about what is under the pointer.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui::{self, Key, Sense, Ui};

use crate::layout::{self, Block, Rect, Style};
use crate::list::{List, Pointer};
use crate::map::{self, Screen};
use crate::scan::{self, ScanError};
use crate::size;
use crate::tree::{NodeId, SharedTree, Tree};
use crate::view::View;

/// Seconds between redrawings of the map and list during a scan. Things move as sizes
/// change, so more often is harder to follow.
pub(crate) const REDRAW_EVERY: f64 = 1.0;

/// A running scan, which ends with what it could not read.
pub type Worker = JoinHandle<Result<Vec<PathBuf>, ScanError>>;

pub struct App {
    tree: Arc<SharedTree>,
    worker: Option<Worker>,
    failure: Option<String>,
    window: Window,
}

struct Window {
    view: View,
    is_scanning: bool,
    unreadable: usize,
    laid_out: Option<LaidOut>,
    list: List,
    shows_list: bool,
    hovered: Option<NodeId>,
}

/// The blocks for one folder at one window size, kept until either changes or,
/// during a scan, for [`REDRAW_EVERY`].
struct LaidOut {
    folder: NodeId,
    area: Rect,
    style: Style,
    blocks: Vec<Block>,
    time: f64,
}

impl App {
    /// Starts scanning `root` in the background.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        let tree = Arc::new(SharedTree::new(Tree::new(&root)));
        let worker = thread::spawn({
            let tree = Arc::clone(&tree);
            move || scan::scan(&root, &tree)
        });
        Self::watching(tree, worker)
    }

    /// Shows a tree while `worker` adds to it.
    #[must_use]
    pub fn watching(tree: Arc<SharedTree>, worker: Worker) -> Self {
        let window = Window::new(&tree.lock(), true);
        Self {
            tree,
            worker: Some(worker),
            failure: None,
            window,
        }
    }

    /// Shows a finished tree.
    #[must_use]
    pub fn showing(tree: Tree) -> Self {
        let window = Window::new(&tree, false);
        Self {
            tree: Arc::new(SharedTree::new(tree)),
            worker: None,
            failure: None,
            window,
        }
    }

    /// The folder on show.
    #[must_use]
    pub fn folder(&self) -> PathBuf {
        self.tree.lock().path(self.window.view.folder())
    }

    #[must_use]
    pub fn is_scanning(&self) -> bool {
        self.worker.is_some()
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        self.finish_scan();
        if let Some(failure) = &self.failure {
            ui.centered_and_justified(|ui| ui.label(failure.as_str()));
            return;
        }
        self.window.draw(ui, &self.tree.lock());
        if self.is_scanning() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }

    fn finish_scan(&mut self) {
        let Some(worker) = self.worker.take_if(|worker| worker.is_finished()) else {
            return;
        };
        match worker.join() {
            Ok(Ok(unreadable)) => self.window.finish(unreadable.len()),
            Ok(Err(error)) => self.failure = Some(error.to_string()),
            Err(_) => self.failure = Some("The scan stopped unexpectedly".to_owned()),
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl Window {
    fn new(tree: &Tree, is_scanning: bool) -> Self {
        Self {
            view: View::new(tree),
            is_scanning,
            unreadable: 0,
            laid_out: None,
            list: List::default(),
            shows_list: true,
            hovered: None,
        }
    }

    /// Draws everything once more, now that nothing will change.
    fn finish(&mut self, unreadable: usize) {
        self.is_scanning = false;
        self.unreadable = unreadable;
        self.laid_out = None;
        self.list.refresh();
    }

    fn draw(&mut self, ui: &mut Ui, tree: &Tree) {
        egui::Panel::top("buttons").show(ui, |ui| self.buttons(ui, tree));
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui, tree));
        let in_list = self.list(ui, tree);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.map(ui, tree, in_list.on));
        if in_list.clicked {
            self.view.select(in_list.on);
        }
        if in_list.double_clicked {
            self.view.zoom_in(tree);
        }
        if ui.input(|input| input.key_pressed(Key::Escape) || input.key_pressed(Key::Backspace)) {
            self.view.zoom_out(tree);
        }
    }

    fn buttons(&mut self, ui: &mut Ui, tree: &Tree) {
        ui.horizontal(|ui| {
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
            ui.toggle_value(&mut self.shows_list, "List");
            ui.label(describe(tree, self.view.folder()));
        });
    }

    fn status(&self, ui: &mut Ui, tree: &Tree) {
        let files = format!("{} files", tree.files());
        ui.horizontal(|ui| {
            if self.is_scanning {
                let found = size::format(tree.size(tree.root()));
                ui.label(format!("Scanning: {files}, {found}"));
                ui.separator();
            }
            if let Some(node) = self.hovered.or(self.view.selected()) {
                ui.label(describe(tree, node));
            } else if !self.is_scanning {
                ui.label(match self.unreadable {
                    0 => files,
                    count => format!("{files}, {count} items could not be read"),
                });
            }
        });
    }

    fn list(&mut self, ui: &mut Ui, tree: &Tree) -> Pointer {
        if !self.shows_list {
            return Pointer::default();
        }
        egui::Panel::right("list")
            .default_size(260.0)
            .size_range(140.0..=600.0)
            .show(ui, |ui| {
                self.list.draw(ui, tree, &self.view, self.is_scanning)
            })
            .inner
    }

    /// `pointed` is the item under the pointer in the list.
    fn map(&mut self, ui: &mut Ui, tree: &Tree, pointed: Option<NodeId>) {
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
        self.lay_out(tree, area, style, ui.input(|input| input.time));
        let blocks = self
            .laid_out
            .as_ref()
            .map_or(&[][..], |laid_out| &laid_out.blocks);
        let painter = ui.painter_at(rect);
        map::paint(&painter, &screen, tree, blocks, self.view.selected());
        if let Some(node) = pointed {
            map::paint_outline(&painter, &screen, blocks, node);
        }

        let under_pointer = response.hover_pos().and_then(|point| {
            let (x, y) = screen.pixel_at(point);
            layout::block_at(blocks, x, y)?.content.node()
        });
        self.hovered = under_pointer.or(pointed);
        if response.clicked() {
            self.view.select(under_pointer);
            self.list.reveal_selected();
        }
        if response.double_clicked() {
            self.view.zoom_in(tree);
        }
    }

    fn lay_out(&mut self, tree: &Tree, area: Rect, style: Style, time: f64) {
        let folder = self.view.folder();
        let is_current = self.laid_out.as_ref().is_some_and(|laid_out| {
            let is_due = laid_out.blocks.is_empty() || time - laid_out.time >= REDRAW_EVERY;
            laid_out.folder == folder
                && laid_out.area == area
                && laid_out.style == style
                && !(self.is_scanning && is_due)
        });
        if !is_current {
            self.laid_out = Some(LaidOut {
                folder,
                area,
                style,
                blocks: layout::classic(tree, folder, area, &style),
                time,
            });
        }
    }
}

fn describe(tree: &Tree, node: NodeId) -> String {
    let size = size::format(tree.size(node));
    format!("{}  ·  {size}", tree.path(node).display())
}
