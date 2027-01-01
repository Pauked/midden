//! Draws each screen, and says what was picked on it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{Id, Modal, Ui};

use super::actions::Action;
use super::{App, Front, Screen};
use crate::about;
use crate::date;
use crate::goto::Known;
use crate::help::{self, Topic};
use crate::options::{self, Picked};
use crate::records_window::{self, RecordsWindow};
use crate::session::Session;
use crate::shortcuts;
use crate::start::{self, Choice, Start};
use crate::window::Wish;

/// Seconds between looking for drives that were plugged in or removed.
const LOOK_FOR_DRIVES_EVERY: f64 = 2.0;

impl App {
    pub(super) fn draw_start(&mut self, ui: &mut Ui) -> Option<Action> {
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
            Choice::ScanHistory => Action::ScanHistory,
            Choice::About => Action::About,
            Choice::Shortcuts => Action::Shortcuts,
            Choice::Help => Action::Help(Topic::Map),
        })
    }

    pub(super) fn draw_map(&mut self, ui: &mut Ui) -> Option<Action> {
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
            Wish::ScanHistory => Some(Action::ScanHistory),
            Wish::Stop => Some(Action::Stop),
            Wish::Settings => Some(Action::Settings),
            Wish::AskToTrash(paths) => Some(Action::AskToTrash(paths)),
            Wish::Trash(paths) => Some(Action::Trash(paths)),
            Wish::Reveal(path) => Some(Action::Reveal(path)),
            Wish::Open(path) => Some(Action::OpenFile(path, None)),
            Wish::OpenWith(path, app) => Some(Action::OpenFile(path, Some(app))),
            Wish::OpenWithOther(path) => Some(Action::OpenFileWithOther(path)),
            Wish::QuickLook(path) => Some(Action::QuickLook(path)),
            Wish::Refresh | Wish::RefreshFolder(_) | Wish::CloseProblem | Wish::Find => None,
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

    /// Whatever is in front of the rest, only for reading.
    pub(super) fn draw_front(&mut self, ui: &Ui) {
        let closes = match &mut self.front {
            Some(Front::About) => match about::draw(ui) {
                Some(about::Choice::Help) => {
                    self.front = Some(Front::Help(Topic::Map));
                    false
                }
                Some(about::Choice::Visit(page)) => match (self.mac.visit)(page) {
                    Ok(()) => false,
                    Err(error) => {
                        let problem = format!("can't open {page}: {error}");
                        match &mut self.session {
                            Some(session) => session.show_problem(problem),
                            None => self.problem = Some(problem),
                        }
                        // It would be hidden behind About.
                        true
                    }
                },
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
    }

    pub(super) fn draw_settings(&mut self, ui: &Ui) {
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

    /// Shows the scan history, of only one folder if it has any.
    pub(super) fn show_records(&mut self, root: Option<&Path>) {
        let records = self.mac.records.load();
        let records = records.map_err(|error| format!("can't read the scan history: {error}"));
        let name = |path: &Path| self.mac.disk.name(path);
        self.shows_records = Some(RecordsWindow::new(records, name, root));
    }

    /// Brings the scan history up to date, if it is on show.
    pub(super) fn reload_records(&mut self) {
        if let Some(shown) = &self.shows_records {
            let place: Option<PathBuf> = shown.place().map(Path::to_owned);
            self.show_records(place.as_deref());
        }
    }

    pub(super) fn draw_records(&mut self, ui: &Ui) {
        let now = self.mac.disk.now();
        let picked = self.shows_records.as_mut();
        match picked.and_then(|window| window.draw(ui, now)) {
            Some(records_window::Picked::Clear) => {
                if let Err(error) = self.mac.records.clear() {
                    self.problem = Some(format!("can't clear the scan history: {error}"));
                }
                self.show_records(None);
            }
            Some(records_window::Picked::Close) => {
                self.shows_records = None;
                self.go_to.take_focus();
            }
            None => {}
        }
    }

    pub(super) fn look_for_drives(&mut self, ui: &Ui) {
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
}
