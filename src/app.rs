//! Moves between the start screen and the map, and remembers the settings.

mod actions;
mod commands;
mod outside;
mod screens;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{Ui, ViewportCommand};
use tracing::{debug, info, warn};

use self::actions::Action;
pub use self::outside::Mac;
use crate::disk::{Disk, Drive};
use crate::goto::GoTo;
use crate::help::Topic;
use crate::keys::Command;
use crate::records_window::RecordsWindow;
use crate::search;
use crate::session::{Kept, Session};
use crate::settings::Settings;
use crate::swipe::Swipe;

pub struct App {
    mac: Mac,
    settings: Settings,
    saved: Settings,
    session: Option<Session>,
    screen: Screen,
    front: Option<Front>,
    /// How many scans are saved, and their size, while the settings are shown.
    shows_settings: Option<(usize, u64)>,
    shows_records: Option<RecordsWindow>,
    swipe: Swipe,
    go_to: GoTo,
    drives: Vec<Drive>,
    drives_time: Option<f64>,
    /// When each drive and favourite was last scanned.
    scanned: HashMap<PathBuf, String>,
    problem: Option<String>,
    title: String,
    /// What a menu has asked for.
    asked: Option<Command>,
    /// Whether the keyboard is with the search box.
    is_typing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Start,
    Map,
    /// The Go to Folder box, in front of the map.
    GoToFolder,
}

/// A window of midden's in front of the rest, only for reading.
#[derive(Clone, Copy)]
enum Front {
    About,
    Shortcuts,
    Help(Topic),
}

impl App {
    /// Opens on the start screen. Nothing is scanned until something is picked.
    #[must_use]
    pub fn new(mut mac: Mac) -> Self {
        let (settings, problem) = match mac.store.load() {
            Ok(settings) => (settings, None),
            Err(error) => (Settings::default(), Some(error.to_string())),
        };
        let mut go_to = GoTo::default();
        go_to.reset();
        Self {
            mac,
            saved: settings.clone(),
            settings,
            session: None,
            screen: Screen::Start,
            front: None,
            shows_settings: None,
            shows_records: None,
            swipe: Swipe::default(),
            go_to,
            drives: Vec::new(),
            drives_time: None,
            scanned: HashMap::new(),
            problem,
            title: String::new(),
            asked: None,
            is_typing: false,
        }
    }

    /// Shows a scan in place of any other.
    pub fn show(&mut self, session: Session) {
        self.session = Some(session);
        self.screen = Screen::Map;
        self.problem = None;
    }

    /// Goes to a folder: straight there if it is in the scan on show, and with a
    /// new scan if not.
    pub fn open(&mut self, path: &Path) {
        self.open_by(path, Session::open);
    }

    /// Goes to a folder with a new scan, even if there is a saved one.
    pub fn open_afresh(&mut self, path: &Path) {
        self.open_by(path, Session::scan);
    }

    fn open_by(&mut self, path: &Path, start: fn(PathBuf, Kept, &'static dyn Disk) -> Session) {
        info!(path = %path.display(), "opening");
        let folder = match self.mac.disk.find(path) {
            Ok(folder) => folder,
            Err(problem) => return self.fail(problem),
        };
        let session = self.session.as_mut();
        if session.is_some_and(|session| session.show(&folder)) {
            debug!("it is in the scan on show");
            self.screen = Screen::Map;
            self.problem = None;
        } else {
            let kept = Kept {
                scans: self.mac.scans.clone(),
                records: self.mac.records.clone(),
            };
            self.show(start(folder, kept, self.mac.disk));
        }
    }

    fn fail(&mut self, problem: String) {
        warn!("{problem}");
        if self.screen == Screen::GoToFolder {
            self.go_to.show_problem(problem);
        } else {
            self.problem = Some(problem);
            self.screen = Screen::Start;
        }
    }

    /// Whether something in front of everything else wants an answer.
    fn is_covered(&self) -> bool {
        let is_asking = self.session.as_ref().is_some_and(Session::is_asking);
        self.front.is_some()
            || self.shows_settings.is_some()
            || self.shows_records.is_some()
            || (is_asking && self.screen == Screen::Map)
    }

    /// Does what a menu asks for, when next drawn.
    pub fn ask(&mut self, command: Command) {
        self.asked = Some(command);
    }

    /// What the title bar says.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    fn update_title(&mut self, ui: &Ui) {
        let session = self.session.as_ref();
        let title = match session.filter(|_| self.screen != Screen::Start) {
            Some(session) => format!("{} – midden", session.name()),
            None => "midden".to_owned(),
        };
        if title != self.title {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// The folder on the map, if the map is on show.
    #[must_use]
    pub fn folder(&self) -> Option<PathBuf> {
        let session = self.session.as_ref()?;
        (self.screen != Screen::Start).then(|| session.folder())
    }

    #[must_use]
    pub fn is_scanning(&self) -> bool {
        self.session.as_ref().is_some_and(Session::is_scanning)
    }

    /// Whether anything is going on in the background.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        let is_saving = self.session.as_ref().is_some_and(Session::is_saving);
        let is_searching = self.session.as_ref().is_some_and(Session::is_searching);
        let is_comparing = self.session.as_ref().is_some_and(Session::is_comparing);
        self.is_scanning() || is_saving || is_searching || is_comparing
    }

    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let was_scanning = self.is_scanning();
        if let Some(Err(problem)) = self.session.as_mut().map(Session::finish_work) {
            self.session = None;
            self.screen = Screen::Start;
            self.fail(problem);
        }
        if was_scanning && !self.is_scanning() {
            self.reload_records();
        }
        let theme = self.settings.appearance.theme();
        if ui.ctx().options(|options| options.theme_preference) != theme {
            ui.ctx().set_theme(theme);
        }
        self.look_for_drives(ui);
        self.is_typing =
            self.screen == Screen::Map && ui.memory(|memory| memory.has_focus(search::box_id()));
        let action = self.command(ui);
        let action = action.or_else(|| dropped_folder(ui).map(Action::Open));
        let picked = match self.screen {
            Screen::Start => self.draw_start(ui),
            Screen::Map | Screen::GoToFolder => self.draw_map(ui),
        };
        // Done last, when nothing is holding the tree.
        if let Some(action) = action.or(picked) {
            self.act(action);
        }
        self.draw_front(ui);
        self.draw_settings(ui);
        self.draw_records(ui);
        self.update_title(ui);
        self.save_settings(ui);
    }

    /// Saves after a change, but not over and over while an edge is dragged.
    fn save_settings(&mut self, ui: &Ui) {
        if self.settings == self.saved || ui.input(|input| input.pointer.any_down()) {
            return;
        }
        self.saved = self.settings.clone();
        if let Err(error) = self.mac.store.save(&self.settings) {
            self.problem = Some(error.to_string());
        }
    }
}

fn dropped_folder(ui: &Ui) -> Option<PathBuf> {
    ui.input(|input| {
        let dropped = input.raw.dropped_files.first()?;
        Some(dropped.path().to_owned())
    })
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}
