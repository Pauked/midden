//! What the shortcuts do to the map and list.

use eframe::egui::Ui;

use super::Window;
use crate::keys::Command;
use crate::list;
use crate::neighbour::{self, Direction};
use crate::settings::{Listed, Settings};
use crate::sort::Sort;
use crate::tree::{NodeId, Tree};

impl Window {
    pub fn obey(
        &mut self,
        ui: &Ui,
        tree: &Tree,
        command: Command,
        settings: &mut Settings,
    ) -> bool {
        if !settings.shows_list
            && let Some(direction) = direction(command)
        {
            self.step_on_map(tree, direction);
            self.is_by_keys = true;
            return true;
        }
        let (listed, sort) = (self.listed(settings), settings.sort);
        match command {
            // It would add things that can't be seen.
            Command::AddNext | Command::AddPrevious if !settings.shows_list => {}
            Command::SelectNext => self.step(ui, tree, (listed, sort), 1),
            Command::SelectPrevious => self.step(ui, tree, (listed, sort), -1),
            Command::AddNext => self.step_run(ui, tree, (listed, sort), 1),
            Command::AddPrevious => self.step_run(ui, tree, (listed, sort), -1),
            Command::OpenSelected | Command::Right => {
                if let Some(node) = list::marked(tree, &self.view, listed) {
                    self.view.open(tree, node);
                }
            }
            Command::Up | Command::Left => self.view.zoom_out(tree),
            Command::Top => self.view.zoom_full(tree),
            Command::Back if !self.view.back(tree) => return false,
            Command::Forward => self.view.forward(tree),
            Command::ToggleList => settings.shows_list = !settings.shows_list,
            Command::ToggleBiggest => {
                if listed == Listed::Found {
                    settings.listed = Listed::Folder;
                }
                self.search.list(false);
                settings.toggle_biggest();
            }
            Command::Find => {
                settings.shows_list = true;
                self.search.open();
            }
            Command::OnlyFound => self.search.toggle_only(),
            Command::ToggleWholeDisk => {
                settings.shows_whole_disk = !settings.shows_whole_disk;
            }
            Command::NextColours => settings.colour_by = settings.colour_by.next(),
            Command::CopyPath => {
                ui.ctx().copy_text(tree.paths_as_text(&self.targets(tree)));
            }
            Command::ToggleFavourite => {
                settings.toggle_favourite(&tree.path(self.view.folder()));
            }
            _ => {}
        }
        self.list.reveal_selected();
        self.is_by_keys = true;
        true
    }

    fn step_on_map(&mut self, tree: &Tree, direction: Direction) {
        let folder = self.view.folder();
        let laid_out = self.laid_out.as_ref();
        // Another folder's blocks are there until this one is drawn.
        let Some(laid_out) = laid_out.filter(|laid_out| laid_out.folder == folder) else {
            return;
        };
        let from = self.view.selected();
        let next = neighbour::of(tree, &laid_out.blocks, folder, from, direction);
        if next.is_some() {
            self.view.select(next);
        }
    }

    fn step(&mut self, ui: &Ui, tree: &Tree, order: (Listed, Sort), steps: isize) {
        let next = self.after(ui, tree, order, steps);
        self.view.select(next);
    }

    fn step_run(&mut self, ui: &Ui, tree: &Tree, order: (Listed, Sort), steps: isize) {
        if let Some(next) = self.after(ui, tree, order, steps) {
            self.list.select_run(tree, &mut self.view, order.0, next);
        }
    }

    fn after(
        &mut self,
        ui: &Ui,
        tree: &Tree,
        order: (Listed, Sort),
        steps: isize,
    ) -> Option<NodeId> {
        let (listed, sort) = order;
        let of = list::Of {
            view: &self.view,
            listed,
            sort,
            is_scanning: self.is_scanning,
            search: &self.search,
            changes: self.changes.as_ref(),
        };
        self.list.step(ui, tree, of, steps)
    }
}

/// Where an arrow key points.
fn direction(command: Command) -> Option<Direction> {
    match command {
        Command::SelectNext => Some(Direction::Down),
        Command::SelectPrevious => Some(Direction::Up),
        Command::Left => Some(Direction::Left),
        Command::Right => Some(Direction::Right),
        _ => None,
    }
}
