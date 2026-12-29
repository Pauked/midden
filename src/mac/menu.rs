//! The menus across the top of the screen. They ask for the same commands as
//! the keyboard, and take their shortcuts from the same table.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use crate::app::App;
use crate::keys::{self, Command};
use crate::words;
use eframe::egui::Context;
use muda::accelerator::Accelerator;
use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use objc2::MainThreadMarker;
use objc2_app_kit::NSWindow;

type Entry = Option<(&'static str, Command)>;

/// `None` is a line between groups.
const FILE: &[Entry] = &[
    Some(("Open…", Command::ShowDrives)),
    Some(("Choose Folder…", Command::ChooseFolder)),
    Some(("Go to Folder…", Command::GoToFolder)),
    Some(("Find…", Command::Find)),
    None,
    Some(("Open File", Command::OpenFile)),
    Some(("Open File With…", Command::OpenFileWith)),
    Some(("Quick Look", Command::QuickLook)),
    None,
    Some(("Scan Again", Command::Refresh)),
    Some(("Stop Scanning", Command::Stop)),
    Some(("Reveal in Finder", Command::Reveal)),
    Some(("Copy Path", Command::CopyPath)),
    Some(("Add or Remove Favourite", Command::ToggleFavourite)),
    None,
    Some(("Move to Trash…", Command::Trash)),
    None,
    Some(("Close Window", Command::CloseWindow)),
];
const GO: &[Entry] = &[
    Some(("Back", Command::Back)),
    Some(("Forward", Command::Forward)),
    Some(("Enclosing Folder", Command::Up)),
    Some(("Top of Scan", Command::Top)),
];
const LIST: (&str, Command) = ("Show or Hide List", Command::ToggleList);
const BIGGEST: (&str, Command) = ("List Biggest Files or Folder", Command::ToggleBiggest);
const ONLY_FOUND: (&str, Command) = ("Show Only What Is Found, or Everything", Command::OnlyFound);
const WHOLE_DISK: (&str, Command) = ("Show or Hide Free Space", Command::ToggleWholeDisk);
const COLOURS: (&str, Command) = ("Change Colours", Command::NextColours);
const SCAN_HISTORY: (&str, Command) = ("Scan History", Command::ScanHistory);
const SETTINGS: (&str, Command) = ("Settings…", Command::Settings);
const LOG: (&str, Command) = ("Show Log in Finder", Command::ShowLog);
const HELP: (&str, Command) = ("midden Help", Command::Help);
const SHORTCUTS: (&str, Command) = ("Keyboard Shortcuts", Command::Shortcuts);

pub struct Menus {
    /// Kept because the menus go if it does.
    _bar: Menu,
    items: Vec<(MenuItem, Command)>,
    picked: Receiver<MenuId>,
}

impl Menus {
    /// Puts the menus in place of the ones a window comes with. Only for the
    /// main thread, once the app has started.
    pub fn new(ctx: &Context) -> muda::Result<Self> {
        // Or macOS adds menu items for tabs, which midden doesn't have.
        if let Some(main_thread) = MainThreadMarker::new() {
            NSWindow::setAllowsAutomaticWindowTabbing(false, main_thread);
        }
        let mut items = Vec::new();
        let bar = Menu::new();

        let about = MenuItem::new("About midden", true, None);
        let (label, command) = SETTINGS;
        let settings = MenuItem::new(label, true, accelerator(command));
        let app = Submenu::new("midden", true);
        app.append_items(&[
            &about,
            &PredefinedMenuItem::separator(),
            &settings,
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(Some("Hide midden")),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::quit(Some("Quit midden")),
        ])?;
        items.push((about, Command::About));
        items.push((settings, command));

        let file = Submenu::new("File", true);
        fill(&file, FILE, &mut items)?;

        let view = Submenu::new("View", true);
        fill(
            &view,
            &[
                Some(LIST),
                Some(BIGGEST),
                Some(ONLY_FOUND),
                Some(WHOLE_DISK),
                Some(COLOURS),
                None,
                Some(SCAN_HISTORY),
                None,
            ],
            &mut items,
        )?;
        // macOS's own, so that its usual keys for this work as well.
        view.append(&PredefinedMenuItem::fullscreen(Some("Enter Full Screen")))?;

        let go = Submenu::new("Go", true);
        fill(&go, GO, &mut items)?;

        let window = Submenu::new("Window", true);
        window.append_items(&[
            &PredefinedMenuItem::minimize(Some("Minimise")),
            &PredefinedMenuItem::maximize(Some("Zoom")),
        ])?;

        let help = Submenu::new("Help", true);
        fill(&help, &[Some(HELP), Some(SHORTCUTS), Some(LOG)], &mut items)?;

        bar.append_items(&[&app, &file, &view, &go, &window, &help])?;
        bar.init_for_nsapp();
        window.set_as_windows_menu_for_nsapp();
        help.set_as_help_menu_for_nsapp();

        let (sender, picked) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            // Fails only if the window has gone, and then nobody is waiting.
            let _ = sender.send(event.id);
            ctx.request_repaint();
        })));
        Ok(Self {
            _bar: bar,
            items,
            picked,
        })
    }

    /// Passes on what was picked, before the app draws.
    pub fn ask(&self, app: &mut App) {
        for id in self.picked.try_iter() {
            if let Some((_, command)) = self.items.iter().find(|(item, _)| *item.id() == id) {
                app.ask(*command);
            }
        }
    }

    /// Greys out what would do nothing just now.
    pub fn update(&self, app: &App) {
        for (item, command) in &self.items {
            let is_offered = app.offers(*command);
            if item.is_enabled() != is_offered {
                item.set_enabled(is_offered);
            }
        }
    }
}

fn fill(
    menu: &Submenu,
    entries: &[Entry],
    items: &mut Vec<(MenuItem, Command)>,
) -> muda::Result<()> {
    for entry in entries {
        if let Some((label, command)) = *entry {
            let item = MenuItem::new(words::localised(label), true, accelerator(command));
            menu.append(&item)?;
            items.push((item, command));
        } else {
            menu.append(&PredefinedMenuItem::separator())?;
        }
    }
    Ok(())
}

fn accelerator(command: Command) -> Option<Accelerator> {
    keys::for_menu(command)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::{
        BIGGEST, COLOURS, FILE, GO, LIST, ONLY_FOUND, SCAN_HISTORY, SETTINGS, SHORTCUTS,
        WHOLE_DISK, accelerator,
    };
    use crate::keys::Command;

    #[test]
    fn every_item_shows_its_shortcut() {
        let entries = FILE.iter().chain(GO).flatten().chain([
            &LIST,
            &BIGGEST,
            &ONLY_FOUND,
            &WHOLE_DISK,
            &COLOURS,
            &SCAN_HISTORY,
            &SETTINGS,
            &SHORTCUTS,
        ]);
        for &(label, command) in entries {
            // Command-O is for the drives, so these have none.
            let has_none = matches!(command, Command::OpenFile | Command::OpenFileWith);
            assert_ne!(accelerator(command).is_some(), has_none, "{label}");
        }
    }
}
