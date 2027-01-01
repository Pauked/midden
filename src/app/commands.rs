//! What the menus, the keyboard and the trackpad ask for, and when they can.

use eframe::egui::{EventFilter, Id, Key, Modifiers, Popup, Ui, ViewportCommand};

use super::actions::Action;
use super::{App, Screen};
use crate::help::Topic;
use crate::keys::{self, Command, Listen};
use crate::search;
use crate::session::Session;

impl App {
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
            | Command::ScanHistory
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
            Command::QuickLook => {
                let session = self.session.as_ref();
                self.screen == Screen::Map && session.is_some_and(Session::may_preview)
            }
            Command::ToggleWholeDisk => {
                let session = self.session.as_ref();
                self.screen == Screen::Map && session.is_some_and(Session::shows_a_drive)
            }
            _ => self.screen == Screen::Map,
        }
    }

    /// What a menu, the keyboard or the trackpad asks for.
    pub(super) fn command(&mut self, ui: &Ui) -> Option<Action> {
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
            Command::ScanHistory => Some(Action::ScanHistory),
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
