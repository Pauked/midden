//! Does what was picked on a screen, in a menu or with the keyboard.

use std::io;
use std::path::{Path, PathBuf};

use tracing::{debug, info};

use super::{App, Front, Mac, Screen};
use crate::help::Topic;
use crate::session::Session;
use crate::words;

#[derive(Debug)]
pub(super) enum Action {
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
    ScanHistory,
}

impl App {
    pub(super) fn act(&mut self, action: Action) {
        debug!(?action, "doing");
        match action {
            Action::Open(path) => self.open(&path),
            Action::ChooseFolder => {
                if let Some(path) = (self.mac.choose_folder)() {
                    self.open(&path);
                }
            }
            Action::Show(screen) => {
                self.go_to.reset();
                self.screen = screen;
            }
            Action::Reveal(path) => self.hand_over(&path, |mac| (mac.reveal)(&path)),
            Action::OpenFile(path, app) => {
                self.hand_over(&path, |mac| (mac.open)(&path, app.as_deref()));
            }
            Action::OpenFileWithOther(path) => {
                if let Some(app) = (self.mac.choose_app)() {
                    self.hand_over(&path, |mac| (mac.open)(&path, Some(&app)));
                }
            }
            // macOS would read all that is in a folder, only to show its icon.
            Action::QuickLook(path)
                if self.mac.disk.is_folder(&path) == Some(true)
                    && !self.mac.disk.is_package(&path) => {}
            Action::QuickLook(path) => {
                self.hand_over(&path, |mac| (mac.quick_look)(&path));
            }
            Action::AskToTrash(paths) => {
                if let Some(session) = &mut self.session {
                    session.ask_to_trash(&paths, &self.mac.home);
                }
            }
            Action::Trash(paths) => self.trash(&paths),
            Action::Stop => self.stop(),
            Action::About => self.front = Some(Front::About),
            Action::Shortcuts => self.front = Some(Front::Shortcuts),
            Action::Help(topic) => self.front = Some(Front::Help(topic)),
            Action::Settings => self.shows_settings = Some(self.mac.scans.usage()),
            Action::ScanHistory => {
                let root = self.session.as_ref().filter(|_| self.screen == Screen::Map);
                let root = root.map(|session| session.root().to_owned());
                self.show_records(root.as_deref());
            }
        }
    }

    /// Has the Mac do something with a file or folder.
    fn hand_over(&mut self, path: &Path, act: impl Fn(&Mac) -> io::Result<()>) {
        // A saved scan can be out of date.
        let is_there = self.mac.disk.is_folder(path).is_some();
        let shown = is_there.then(|| act(&self.mac));
        let Some(session) = &mut self.session else {
            return;
        };
        match shown {
            None => session.show_missing(path),
            Some(Ok(())) => session.clear_problem(),
            Some(Err(error)) => {
                session.show_problem(format!("can't show {}: {error}", path.display()));
            }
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
}
