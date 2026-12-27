//! One scan and the window onto it: a row of buttons, the map, a list of the
//! folder on show, and a line about what is under the pointer.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui::{self, Key, Sense, Ui};

use crate::layout::{self, Block, Rect, Style};
use crate::list::{List, Pointer};
use crate::map::{self, Screen};
use crate::scan::{self, ScanError};
use crate::settings::Settings;
use crate::size;
use crate::tree::{NodeId, SharedTree, Tree};
use crate::view::View;

/// Seconds between redrawings of the map and list during a scan. Things move as sizes
/// change, so more often is harder to follow.
pub(crate) const REDRAW_EVERY: f64 = 1.0;

/// A running scan, which ends with what it could not read.
pub type Worker = JoinHandle<Result<Vec<PathBuf>, ScanError>>;

pub struct Session {
    tree: Arc<SharedTree>,
    worker: Option<Worker>,
    window: Window,
}

/// What the buttons ask for that the session can't do itself.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    OpenAnother,
    GoToFolder,
}

/// Stops the scan, as nobody will see the rest of it.
impl Drop for Session {
    fn drop(&mut self) {
        self.tree.stop();
    }
}

struct Window {
    view: View,
    is_scanning: bool,
    unreadable: usize,
    laid_out: Option<LaidOut>,
    list: List,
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

impl Session {
    /// Starts scanning `root` in the background.
    #[must_use]
    pub fn scanning(root: PathBuf) -> Self {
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

    #[must_use]
    pub fn tree(&self) -> &SharedTree {
        &self.tree
    }

    /// Shows a folder that the scan has found. `false` if it has not.
    pub fn show(&mut self, path: &Path) -> bool {
        let folder = self.tree.lock().folder_at(path);
        if let Some(folder) = folder {
            self.window.view.show(folder);
        }
        folder.is_some()
    }

    /// `takes_keys` is off while something in front of the window has them.
    pub fn draw(&mut self, ui: &mut Ui, settings: &mut Settings, takes_keys: bool) -> Option<Wish> {
        let wish = self
            .window
            .draw(ui, &self.tree.lock(), settings, takes_keys);
        if self.is_scanning() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        wish
    }

    /// Notices when the scan ends. The error is why it could not finish.
    pub fn finish_scan(&mut self) -> Result<(), String> {
        let Some(worker) = self.worker.take_if(|worker| worker.is_finished()) else {
            return Ok(());
        };
        match worker.join() {
            Ok(Ok(unreadable)) => {
                self.window.finish(unreadable.len());
                Ok(())
            }
            Ok(Err(error)) => Err(error.to_string()),
            Err(_) => Err("the scan stopped unexpectedly".to_owned()),
        }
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

    fn draw(
        &mut self,
        ui: &mut Ui,
        tree: &Tree,
        settings: &mut Settings,
        takes_keys: bool,
    ) -> Option<Wish> {
        let wish = egui::Panel::top("buttons")
            .show(ui, |ui| self.buttons(ui, tree, settings))
            .inner;
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui, tree));
        let in_list = self.list(ui, tree, settings);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.map(ui, tree, in_list.on));
        if in_list.clicked {
            self.view.select(in_list.on);
        }
        if in_list.double_clicked {
            self.view.zoom_in(tree);
        }
        let goes_up = |input: &egui::InputState| {
            input.key_pressed(Key::Escape) || input.key_pressed(Key::Backspace)
        };
        if takes_keys && ui.input(goes_up) {
            self.view.zoom_out(tree);
        }
        wish
    }

    fn buttons(&mut self, ui: &mut Ui, tree: &Tree, settings: &mut Settings) -> Option<Wish> {
        let mut wish = None;
        ui.horizontal(|ui| {
            if ui.button("Open").clicked() {
                wish = Some(Wish::OpenAnother);
            }
            let go = ui.button("Go to Folder");
            if go.on_hover_text("Shift-Command-G").clicked() {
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
            let path = tree.path(self.view.folder());
            let mut is_favourite = settings.is_favourite(&path);
            if ui.toggle_value(&mut is_favourite, "Favourite").clicked() {
                settings.toggle_favourite(&path);
            }
            ui.label(describe(tree, self.view.folder()));
        });
        wish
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

    fn list(&mut self, ui: &mut Ui, tree: &Tree, settings: &mut Settings) -> Pointer {
        if !settings.shows_list {
            return Pointer::default();
        }
        let panel = egui::Panel::right("list")
            .default_size(f32::from(settings.list_width))
            .size_range(140.0..=600.0)
            .show(ui, |ui| {
                self.list.draw(ui, tree, &self.view, self.is_scanning)
            });
        settings.list_width = panel.response.rect.width().round() as u16;
        panel.inner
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
