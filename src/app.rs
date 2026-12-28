//! Moves between the start screen and the map, and remembers the settings.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{EventFilter, Id, Key, Modal, Modifiers, Popup, Ui, ViewportCommand};

use crate::about;
use crate::cache::Cache;
use crate::date;
use crate::disk::{Disk, Drive};
use crate::goto::{GoTo, Known};
use crate::help::{self, Topic};
use crate::keys::{self, Command, Listen};
use crate::options::{self, Picked};
use crate::search;
use crate::session::Session;
use crate::settings::{Settings, Store};
use crate::shortcuts;
use crate::start::{self, Choice, Start};
use crate::swipe::Swipe;
use crate::system::MacDisk;
use crate::window::Wish;
use crate::words;
use tracing::{debug, info, warn};

/// Seconds between looking for drives that were plugged in or removed.
const LOOK_FOR_DRIVES_EVERY: f64 = 2.0;

/// What the app gets from the Mac it runs on.
pub struct Mac {
    pub home: PathBuf,
    pub store: Store,
    /// Where the latest scans are kept.
    pub scans: Cache,
    pub disk: &'static dyn Disk,
    pub drives: fn() -> Vec<Drive>,
    /// Asks for a folder with the usual window.
    pub choose_folder: fn() -> Option<PathBuf>,
    /// Opens a file in the app given, or the usual one.
    pub open: fn(&Path, Option<&Path>) -> io::Result<()>,
    /// Asks for an app with the usual window.
    pub choose_app: fn() -> Option<PathBuf>,
    /// Shows what is in a file without opening it.
    pub quick_look: fn(&Path) -> io::Result<()>,
    /// Shows a file or folder in the Finder.
    pub reveal: fn(&Path) -> io::Result<()>,
    /// Moves a file or folder to the Trash.
    pub trash: fn(&Path) -> io::Result<()>,
    /// What midden says it did, if it says so anywhere.
    pub log: Option<PathBuf>,
}

impl Mac {
    /// One where nothing is saved and nothing outside the app happens, to start
    /// from when most of it doesn't matter.
    #[must_use]
    pub fn inert(home: impl Into<PathBuf>) -> Self {
        Self {
            home: home.into(),
            store: Store::default(),
            scans: Cache::default(),
            disk: &MacDisk,
            drives: Vec::new,
            choose_folder: || None,
            open: |_, _| Ok(()),
            choose_app: || None,
            quick_look: |_| Ok(()),
            reveal: |_| Ok(()),
            trash: |_| Ok(()),
            log: None,
        }
    }
}

pub struct App {
    mac: Mac,
    settings: Settings,
    saved: Settings,
    session: Option<Session>,
    screen: Screen,
    front: Option<Front>,
    /// How many scans are saved, and their size, while the settings are shown.
    shows_settings: Option<(usize, u64)>,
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

#[derive(Debug)]
enum Action {
    Open(PathBuf),
    OpenFile(PathBuf, Option<PathBuf>),
    OpenFileWithOther(PathBuf),
    QuickLook(PathBuf),
    ChooseFolder,
    Reveal(PathBuf),
    AskToTrash(Vec<PathBuf>),
    Trash(Vec<PathBuf>),
    Stop,
    Show(Screen),
    About,
    Shortcuts,
    Help(Topic),
    Settings,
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
            self.show(Session::open(folder, self.mac.scans.clone(), self.mac.disk));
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

    /// Has the Mac do something with a file or folder.
    fn hand_over(&mut self, path: &Path, act: impl Fn(&Mac) -> io::Result<()>) {
        // A saved scan can be out of date.
        let shown = if self.mac.disk.is_folder(path).is_some() {
            act(&self.mac).map_err(|error| format!("can't show {}: {error}", path.display()))
        } else {
            Err(format!("{} isn't there any more", path.display()))
        };
        if let (Err(problem), Some(session)) = (shown, &mut self.session) {
            session.show_problem(problem);
        }
    }

    /// Moves things to the Trash, now that it has been agreed to.
    fn trash(&mut self, paths: &[PathBuf]) {
        let Some(session) = &mut self.session else {
            return;
        };
        // Checked again, as the question may have been there for hours.
        if let Some(problem) = session.trash_problem(paths, &self.mac.home) {
            return session.show_problem(problem);
        }
        let trash = |path: &PathBuf| {
            (self.mac.trash)(path).map_err(|error| {
                format!(
                    "can't move {} to the {}: {error}",
                    path.display(),
                    words::trash()
                )
            })
        };
        // Stops at the first that macOS refuses, as the rest are likely to go
        // the same way.
        let refused = paths
            .iter()
            .enumerate()
            .find_map(|(index, path)| Some((index, trash(path).err()?)));
        let moved = refused.as_ref().map_or(paths.len(), |(index, _)| *index);
        session.trashed(&paths[..moved]);
        if let Some((_, problem)) = refused {
            session.show_problem(problem);
        }
    }

    /// Stops scanning. What a first scan has found so far is of no use, as every
    /// size could be wrong.
    fn stop(&mut self) {
        let stopped = self.session.as_mut().map(Session::stop_refresh);
        info!("stopped scanning");
        if stopped == Some(false) {
            self.session = None;
            self.screen = Screen::Start;
        }
    }

    /// Whether something in front of everything else wants an answer.
    fn is_covered(&self) -> bool {
        let is_asking = self.session.as_ref().is_some_and(Session::is_asking);
        self.front.is_some()
            || self.shows_settings.is_some()
            || (is_asking && self.screen == Screen::Map)
    }

    /// Does what a menu asks for, when next drawn.
    pub fn ask(&mut self, command: Command) {
        self.asked = Some(command);
    }

    /// Whether a command would do anything just now.
    #[must_use]
    pub fn offers(&self, command: Command) -> bool {
        let is_covered = self.is_covered() || self.screen == Screen::GoToFolder;
        match command {
            Command::FullScreen | Command::Minimise | Command::CloseWindow => true,
            _ if is_covered => false,
            Command::ChooseFolder
            | Command::GoToFolder
            | Command::OpenFavourite(_)
            | Command::Settings
            | Command::About
            | Command::Shortcuts
            | Command::Help => true,
            Command::ShowLog => self.mac.log.is_some(),
            Command::Forward => self.session.is_some(),
            // While typing, its keys are for clearing the text.
            Command::Trash => self.screen == Screen::Map && !self.is_scanning() && !self.is_typing,
            Command::Stop => {
                let session = self.session.as_ref();
                self.screen == Screen::Map && session.is_some_and(Session::can_stop)
            }
            Command::OnlyFound => {
                let session = self.session.as_ref();
                self.screen == Screen::Map && session.is_some_and(Session::has_found)
            }
            Command::OpenFile | Command::OpenFileWith => {
                let session = self.session.as_ref();
                self.screen == Screen::Map && session.and_then(Session::selected_file).is_some()
            }
            Command::ToggleWholeDisk => {
                let session = self.session.as_ref();
                self.screen == Screen::Map && session.is_some_and(Session::shows_a_drive)
            }
            _ => self.screen == Screen::Map,
        }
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
        if let Some(Err(problem)) = self.session.as_mut().map(Session::finish_work) {
            self.session = None;
            self.screen = Screen::Start;
            self.fail(problem);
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
        let action = action.or(picked);
        if let Some(action) = &action {
            debug!(?action, "doing");
        }
        match action {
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
            Some(Action::Reveal(path)) => self.hand_over(&path, |mac| (mac.reveal)(&path)),
            Some(Action::OpenFile(path, app)) => {
                self.hand_over(&path, |mac| (mac.open)(&path, app.as_deref()));
            }
            Some(Action::OpenFileWithOther(path)) => {
                if let Some(app) = (self.mac.choose_app)() {
                    self.hand_over(&path, |mac| (mac.open)(&path, Some(&app)));
                }
            }
            Some(Action::QuickLook(path)) => {
                self.hand_over(&path, |mac| (mac.quick_look)(&path));
            }
            Some(Action::AskToTrash(paths)) => {
                if let Some(session) = &mut self.session {
                    session.ask_to_trash(&paths, &self.mac.home);
                }
            }
            Some(Action::Trash(paths)) => self.trash(&paths),
            Some(Action::Stop) => self.stop(),
            Some(Action::About) => self.front = Some(Front::About),
            Some(Action::Shortcuts) => self.front = Some(Front::Shortcuts),
            Some(Action::Help(topic)) => self.front = Some(Front::Help(topic)),
            Some(Action::Settings) => self.shows_settings = Some(self.mac.scans.usage()),
            None => {}
        }
        let closes = match &mut self.front {
            Some(Front::About) => match about::draw(ui) {
                Some(about::Choice::Help) => {
                    self.front = Some(Front::Help(Topic::Map));
                    false
                }
                choice => choice.is_some(),
            },
            Some(Front::Shortcuts) => shortcuts::draw(ui),
            Some(Front::Help(topic)) => help::draw(ui, topic),
            None => false,
        };
        if closes {
            self.front = None;
            self.go_to.take_focus();
        }
        self.draw_settings(ui);
        self.update_title(ui);
        self.save_settings(ui);
    }

    /// What a menu, the keyboard or the trackpad asks for.
    fn command(&mut self, ui: &Ui) -> Option<Action> {
        if let Some(asked) = self.asked.take() {
            return self.offers(asked).then(|| self.obey(ui, asked)).flatten();
        }
        let is_covered = self.is_covered() || Popup::is_any_open(ui.ctx());
        if is_covered || self.screen == Screen::GoToFolder {
            change_window(ui, keys::pressed(ui, Listen::ForWindow)?);
            return None;
        }
        if self.screen == Screen::Map
            && let Some(session) = &mut self.session
            && session.is_finding()
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            session.close_search();
            return None;
        }
        let button = ui.memory(|memory| memory.focused());
        let listen = match (self.screen, button) {
            _ if self.is_typing => Listen::Searching,
            (Screen::Map, None) => Listen::All,
            (Screen::Map, Some(button)) => {
                keep_arrows(ui, button);
                Listen::WithArrows
            }
            // Plain keys are for typing with.
            _ => Listen::WithCommand,
        };
        let command = keys::pressed(ui, listen);
        if let (Listen::WithArrows, Some(_), Some(button)) = (listen, command, button) {
            // The keyboard is back with the files.
            ui.memory_mut(|memory| memory.surrender_focus(button));
        }
        let command = match (listen, command) {
            // Goes down to what was found, and stays there.
            (Listen::Searching, Some(Command::SelectNext | Command::OpenSelected)) => {
                ui.memory_mut(|memory| memory.surrender_focus(search::box_id()));
                Some(Command::SelectNext)
            }
            _ => command,
        };
        let command = command.or_else(|| self.swipe.finished(ui))?;
        self.obey(ui, command)
    }

    fn obey(&mut self, ui: &Ui, command: Command) -> Option<Action> {
        let is_map = self.screen == Screen::Map;
        match command {
            Command::FullScreen | Command::Minimise | Command::CloseWindow => {
                change_window(ui, command);
                None
            }
            Command::GoToFolder if is_map => Some(Action::Show(Screen::GoToFolder)),
            Command::GoToFolder => Some(Action::Show(Screen::Start)),
            Command::ChooseFolder => Some(Action::ChooseFolder),
            Command::ShowDrives => Some(Action::Show(Screen::Start)),
            Command::About => Some(Action::About),
            Command::Shortcuts => Some(Action::Shortcuts),
            Command::Help if self.is_typing => Some(Action::Help(Topic::Finding)),
            Command::Help => Some(Action::Help(Topic::Map)),
            Command::Settings => Some(Action::Settings),
            Command::ShowLog => self.mac.log.clone().map(Action::Reveal),
            Command::OpenFavourite(index) => {
                let favourite = self.settings.favourites.get(index);
                favourite.cloned().map(Action::Open)
            }
            Command::Forward if !is_map => self.session.as_ref().map(|_| Action::Show(Screen::Map)),
            Command::Reveal if is_map => {
                let session = self.session.as_ref()?;
                Some(Action::Reveal(session.target()))
            }
            Command::QuickLook if is_map => {
                let session = self.session.as_ref()?;
                Some(Action::QuickLook(session.target()))
            }
            Command::OpenFile if is_map => {
                let file = self.session.as_ref()?.selected_file()?;
                Some(Action::OpenFile(file, None))
            }
            Command::OpenFileWith if is_map => {
                let file = self.session.as_ref()?.selected_file()?;
                Some(Action::OpenFileWithOther(file))
            }
            Command::Stop => (is_map && self.offers(Command::Stop)).then_some(Action::Stop),
            Command::Trash if is_map => {
                let session = self.session.as_ref()?;
                Some(Action::AskToTrash(session.targets()))
            }
            _ if is_map => {
                let session = self.session.as_mut()?;
                let has_moved = session.obey(ui, command, &mut self.settings);
                (!has_moved).then_some(Action::Show(Screen::Start))
            }
            _ => None,
        }
    }

    fn draw_settings(&mut self, ui: &Ui) {
        let Some(scans) = self.shows_settings else {
            return;
        };
        match options::draw(ui, &mut self.settings, scans) {
            Some(Picked::ClearScans) => {
                if let Err(error) = self.mac.scans.clear() {
                    self.problem = Some(format!("can't clear the saved scans: {error}"));
                }
                self.shows_settings = Some(self.mac.scans.usage());
                // So that the start screen stops giving their dates.
                self.drives_time = None;
            }
            Some(Picked::Close) => {
                self.shows_settings = None;
                self.go_to.take_focus();
            }
            None => {}
        }
    }

    fn draw_start(&mut self, ui: &mut Ui) -> Option<Action> {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(LOOK_FOR_DRIVES_EVERY));
        let start = Start {
            drives: &self.drives,
            known: Known {
                home: &self.mac.home,
                disk: self.mac.disk,
                places: &start::places(&self.drives, &self.settings.favourites),
                scan: self.session.as_ref().map(Session::tree),
            },
            problem: self.problem.as_deref(),
            scanned: &self.scanned,
        };
        let choice = start.draw(ui, &mut self.go_to, &mut self.settings);
        choice.map(|choice| match choice {
            Choice::Open(path) => Action::Open(path),
            Choice::ChooseFolder => Action::ChooseFolder,
            Choice::Back => Action::Show(Screen::Map),
            Choice::About => Action::About,
            Choice::Shortcuts => Action::Shortcuts,
            Choice::Help => Action::Help(Topic::Map),
        })
    }

    fn draw_map(&mut self, ui: &mut Ui) -> Option<Action> {
        let Some(session) = &mut self.session else {
            return Some(Action::Show(Screen::Start));
        };
        let wish = session.draw(ui, &mut self.settings);
        if self.screen == Screen::GoToFolder {
            return self.draw_go_to(ui);
        }
        match wish? {
            Wish::OpenAnother => Some(Action::Show(Screen::Start)),
            Wish::GoToFolder => Some(Action::Show(Screen::GoToFolder)),
            Wish::About => Some(Action::About),
            Wish::HelpFinding => Some(Action::Help(Topic::Finding)),
            Wish::Stop => Some(Action::Stop),
            Wish::Settings => Some(Action::Settings),
            Wish::AskToTrash(paths) => Some(Action::AskToTrash(paths)),
            Wish::Trash(paths) => Some(Action::Trash(paths)),
            Wish::Reveal(path) => Some(Action::Reveal(path)),
            Wish::Open(path) => Some(Action::OpenFile(path, None)),
            Wish::OpenWith(path, app) => Some(Action::OpenFile(path, Some(app))),
            Wish::OpenWithOther(path) => Some(Action::OpenFileWithOther(path)),
            Wish::QuickLook(path) => Some(Action::QuickLook(path)),
            Wish::Refresh | Wish::Find => None,
        }
    }

    fn draw_go_to(&mut self, ui: &Ui) -> Option<Action> {
        let known = Known {
            home: &self.mac.home,
            disk: self.mac.disk,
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
            let places = start::places(&self.drives, &self.settings.favourites);
            let now = self.mac.disk.now();
            self.scanned = places
                .into_iter()
                .filter_map(|place| {
                    let time = self.mac.scans.saved_at(&place)?;
                    Some((place, format!("scanned {}", date::format(time, now))))
                })
                .collect();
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

/// Stops egui moving from button to button with the arrows, which are for going
/// through the files. Tab does that.
fn keep_arrows(ui: &Ui, button: Id) {
    let arrows = EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..EventFilter::default()
    };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(button, arrows));
}

fn change_window(ui: &Ui, command: Command) {
    let change = match command {
        Command::FullScreen => {
            let is_full = ui.input(|input| input.viewport().fullscreen.unwrap_or(false));
            ViewportCommand::Fullscreen(!is_full)
        }
        Command::Minimise => ViewportCommand::Minimized(true),
        Command::CloseWindow => ViewportCommand::Close,
        _ => return,
    };
    ui.ctx().send_viewport_cmd(change);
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
