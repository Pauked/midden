//! The window: a row of buttons, the map, and a line about what is under the
//! pointer.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui::{self, Key, Sense, Ui};

use crate::layout::{self, Block, Rect, Style};
use crate::map::{self, Screen};
use crate::scan::{self, Progress, Scan, ScanError};
use crate::size;
use crate::tree::NodeId;
use crate::view::View;

pub struct App {
    state: State,
}

enum State {
    Scanning(Scanning),
    Ready(Box<Ready>),
    Failed(String),
}

struct Scanning {
    root: PathBuf,
    progress: Arc<Progress>,
    worker: JoinHandle<Result<Scan, ScanError>>,
}

struct Ready {
    view: View,
    files: u64,
    unreadable: usize,
    laid_out: Option<LaidOut>,
    hovered: Option<NodeId>,
}

/// The blocks for one folder at one window size, kept until either changes.
struct LaidOut {
    folder: NodeId,
    area: Rect,
    style: Style,
    blocks: Vec<Block>,
}

impl App {
    /// Starts scanning `root` in the background.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        let progress = Arc::new(Progress::default());
        let worker = thread::spawn({
            let (root, progress) = (root.clone(), Arc::clone(&progress));
            move || scan::scan(&root, &progress)
        });
        Self {
            state: State::Scanning(Scanning {
                root,
                progress,
                worker,
            }),
        }
    }

    /// Shows a finished scan.
    #[must_use]
    pub fn showing(scan: Scan) -> Self {
        Self {
            state: State::Ready(Box::new(Ready::new(scan))),
        }
    }

    /// The folder on show, once there is one.
    #[must_use]
    pub fn folder(&self) -> Option<PathBuf> {
        match &self.state {
            State::Ready(ready) => Some(ready.view.path(ready.view.folder())),
            State::Scanning(_) | State::Failed(_) => None,
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        self.collect_finished_scan();
        match &mut self.state {
            State::Scanning(scanning) => scanning.draw(ui),
            State::Ready(ready) => ready.draw(ui),
            State::Failed(message) => {
                ui.centered_and_justified(|ui| ui.label(message.as_str()));
            }
        }
    }

    fn collect_finished_scan(&mut self) {
        if !matches!(&self.state, State::Scanning(scanning) if scanning.worker.is_finished()) {
            return;
        }
        let placeholder = State::Failed(String::new());
        if let State::Scanning(scanning) = std::mem::replace(&mut self.state, placeholder) {
            self.state = match scanning.worker.join() {
                Ok(Ok(scan)) => State::Ready(Box::new(Ready::new(scan))),
                Ok(Err(error)) => State::Failed(error.to_string()),
                Err(_) => State::Failed("The scan stopped unexpectedly".to_owned()),
            };
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl Scanning {
    fn draw(&self, ui: &mut Ui) {
        ui.centered_and_justified(|ui| {
            ui.label(format!(
                "Scanning {}\n{} files, {}",
                self.root.display(),
                self.progress.files(),
                size::format(self.progress.bytes()),
            ));
        });
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
}

impl Ready {
    fn new(scan: Scan) -> Self {
        Self {
            view: View::new(scan.tree),
            files: scan.files,
            unreadable: scan.unreadable.len(),
            laid_out: None,
            hovered: None,
        }
    }

    fn draw(&mut self, ui: &mut Ui) {
        egui::Panel::top("buttons").show(ui, |ui| self.buttons(ui));
        egui::Panel::bottom("status").show(ui, |ui| ui.label(self.status()));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.map(ui));
        if ui.input(|input| input.key_pressed(Key::Escape) || input.key_pressed(Key::Backspace)) {
            self.view.zoom_out();
        }
    }

    fn buttons(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let mut button = |label, enabled| ui.add_enabled(enabled, egui::Button::new(label));
            if button("Zoom In", self.view.can_zoom_in()).clicked() {
                self.view.zoom_in();
            }
            if button("Zoom Out", self.view.can_zoom_out()).clicked() {
                self.view.zoom_out();
            }
            if button("Zoom Full", self.view.can_zoom_out()).clicked() {
                self.view.zoom_full();
            }
            ui.label(self.describe(self.view.folder()));
        });
    }

    fn status(&self) -> String {
        if let Some(node) = self.hovered.or(self.view.selected()) {
            return self.describe(node);
        }
        let files = format!("{} files", self.files);
        match self.unreadable {
            0 => files,
            count => format!("{files}, {count} items could not be read"),
        }
    }

    fn describe(&self, node: NodeId) -> String {
        let size = size::format(self.view.tree().size(node));
        format!("{}  ·  {size}", self.view.path(node).display())
    }

    fn map(&mut self, ui: &mut Ui) {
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
        self.lay_out(area, Style::CLASSIC.scaled(screen.pixels_per_point));
        let blocks = self
            .laid_out
            .as_ref()
            .map_or(&[][..], |laid_out| &laid_out.blocks);
        map::paint(
            &ui.painter_at(rect),
            &screen,
            self.view.tree(),
            blocks,
            self.view.selected(),
        );

        self.hovered = response.hover_pos().and_then(|point| {
            let (x, y) = screen.pixel_at(point);
            layout::block_at(blocks, x, y)?.content.node()
        });
        if response.clicked() {
            self.view.select(self.hovered);
        }
        if response.double_clicked() {
            self.view.zoom_in();
        }
    }

    fn lay_out(&mut self, area: Rect, style: Style) {
        let folder = self.view.folder();
        let is_current = self.laid_out.as_ref().is_some_and(|laid_out| {
            laid_out.folder == folder && laid_out.area == area && laid_out.style == style
        });
        if !is_current {
            self.laid_out = Some(LaidOut {
                folder,
                area,
                style,
                blocks: layout::classic(self.view.tree(), folder, area, &style),
            });
        }
    }
}
