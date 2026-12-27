//! Moves between the start screen and the map, and remembers the settings.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{Id, Key, KeyboardShortcut, Modal, Modifiers, Ui};

use crate::goto::{GoTo, Known};
use crate::session::{Session, Wish};
use crate::settings::{Settings, Store};
use crate::start::{self, Choice, Start};
use crate::volumes::Drive;

const GO_TO_FOLDER: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::G);
const CHOOSE_FOLDER: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
/// Seconds between looking for drives that were plugged in or removed.
const LOOK_FOR_DRIVES_EVERY: f64 = 2.0;

/// What the app gets from the Mac it runs on.
pub struct Mac {
    pub home: PathBuf,
    pub store: Store,
    pub drives: fn() -> Vec<Drive>,
    /// Asks for a folder with the usual window.
    pub choose_folder: fn() -> Option<PathBuf>,
}

pub struct App {
    mac: Mac,
    settings: Settings,
    saved: Settings,
    session: Option<Session>,
    screen: Screen,
    go_to: GoTo,
    drives: Vec<Drive>,
    drives_time: Option<f64>,
    problem: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Start,
    Map,
    /// The Go to Folder box, in front of the map.
    GoToFolder,
}

enum Action {
    Open(PathBuf),
    ChooseFolder,
    Show(Screen),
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
            go_to,
            drives: Vec::new(),
            drives_time: None,
            problem,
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
        let folder = match fs::canonicalize(path) {
            Ok(folder) if folder.is_dir() => folder,
            Ok(_) => return self.fail(format!("{} isn't a folder", path.display())),
            Err(error) => return self.fail(format!("can't open {}: {error}", path.display())),
        };
        let session = self.session.as_mut();
        if session.is_some_and(|session| session.show(&folder)) {
            self.screen = Screen::Map;
            self.problem = None;
        } else {
            self.show(Session::scanning(folder));
        }
    }

    fn fail(&mut self, problem: String) {
        if self.screen == Screen::GoToFolder {
            self.go_to.show_problem(problem);
        } else {
            self.problem = Some(problem);
            self.screen = Screen::Start;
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

    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        if let Some(Err(problem)) = self.session.as_mut().map(Session::finish_scan) {
            self.session = None;
            self.screen = Screen::Start;
            self.problem = Some(problem);
        }
        self.look_for_drives(ui);
        let action = self.shortcut(ui);
        let action = action.or_else(|| dropped_folder(ui).map(Action::Open));
        let picked = match self.screen {
            Screen::Start => self.draw_start(ui),
            Screen::Map | Screen::GoToFolder => self.draw_map(ui),
        };
        // Done last, when nothing is holding the tree.
        match action.or(picked) {
            Some(Action::Open(path)) => self.open(&path),
            Some(Action::ChooseFolder) => {
                if let Some(path) = (self.mac.choose_folder)() {
                    self.open(&path);
                }
            }
            Some(Action::Show(screen)) => {
                self.go_to.reset();
                self.screen = screen;
            }
            None => {}
        }
        self.save_settings(ui);
    }

    fn shortcut(&self, ui: &Ui) -> Option<Action> {
        ui.input_mut(|input| {
            if input.consume_shortcut(&GO_TO_FOLDER) {
                return Some(Action::Show(match self.screen {
                    Screen::Start => Screen::Start,
                    Screen::Map | Screen::GoToFolder => Screen::GoToFolder,
                }));
            }
            input
                .consume_shortcut(&CHOOSE_FOLDER)
                .then_some(Action::ChooseFolder)
        })
    }

    fn draw_start(&mut self, ui: &mut Ui) -> Option<Action> {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(LOOK_FOR_DRIVES_EVERY));
        let start = Start {
            drives: &self.drives,
            known: Known {
                home: &self.mac.home,
                places: &start::places(&self.drives, &self.settings.favourites),
                scan: self.session.as_ref().map(Session::tree),
            },
            problem: self.problem.as_deref(),
        };
        let choice = start.draw(ui, &mut self.go_to, &mut self.settings);
        choice.map(|choice| match choice {
            Choice::Open(path) => Action::Open(path),
            Choice::ChooseFolder => Action::ChooseFolder,
            Choice::Back => Action::Show(Screen::Map),
        })
    }

    fn draw_map(&mut self, ui: &mut Ui) -> Option<Action> {
        let Some(session) = &mut self.session else {
            return Some(Action::Show(Screen::Start));
        };
        let is_covered = self.screen == Screen::GoToFolder;
        let wish = session.draw(ui, &mut self.settings, !is_covered);
        if is_covered {
            return self.draw_go_to(ui);
        }
        wish.map(|wish| {
            Action::Show(match wish {
                Wish::OpenAnother => Screen::Start,
                Wish::GoToFolder => Screen::GoToFolder,
            })
        })
    }

    fn draw_go_to(&mut self, ui: &Ui) -> Option<Action> {
        let known = Known {
            home: &self.mac.home,
            places: &start::places(&self.drives, &self.settings.favourites),
            scan: self.session.as_ref().map(Session::tree),
        };
        let modal = Modal::new(Id::unique("go to")).show(ui.ctx(), |ui| {
            ui.set_width(480.0_f32.min(ui.ctx().content_rect().width() - 40.0));
            ui.strong("Go to Folder");
            self.go_to.draw(ui, &known)
        });
        let closes = modal.should_close();
        let picked = modal.inner.map(Action::Open);
        picked.or(closes.then_some(Action::Show(Screen::Map)))
    }

    fn look_for_drives(&mut self, ui: &Ui) {
        let time = ui.input(|input| input.time);
        let is_due = self
            .drives_time
            .is_none_or(|last| time - last >= LOOK_FOR_DRIVES_EVERY);
        if is_due {
            self.drives = (self.mac.drives)();
            self.drives_time = Some(time);
        }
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
