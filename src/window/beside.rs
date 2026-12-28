//! The list beside the map, with its tabs and what is above them.

use eframe::egui::{self, Ui};

use super::{News, Window};
use crate::changes_list;
use crate::details;
use crate::list::{self, Click, Pointer};
use crate::settings::{Listed, Settings};
use crate::tree::{NodeId, Tree};

impl Window {
    /// What the list is of just now.
    pub(super) fn listed(&self, settings: &Settings) -> Listed {
        match self.search.is_listed() {
            true => Listed::Found,
            false if settings.listed == Listed::Changes && self.changes.is_none() => Listed::Folder,
            false => settings.listed,
        }
    }

    pub(super) fn list(
        &mut self,
        ui: &mut Ui,
        tree: &Tree,
        settings: &mut Settings,
        news: &News,
    ) -> Pointer {
        if !settings.shows_list {
            return Pointer::default();
        }
        let panel = egui::Panel::right("list")
            .default_size(f32::from(settings.list_width))
            .size_range(140.0..=600.0)
            .show(ui, |ui| {
                if settings.shows_details_in_list {
                    details::above_list(ui, tree, self.in_question(), &news.name, news.now);
                }
                ui.horizontal_wrapped(|ui| {
                    let listed = self.listed(settings);
                    let tab =
                        |ui: &mut Ui, of, name| ui.selectable_label(listed == of, name).clicked();
                    let changes = self.changes.is_some();
                    for (of, name) in [
                        Some((Listed::Folder, "This Folder")),
                        Some((Listed::Biggest, "Biggest Files")),
                        changes.then_some((Listed::Changes, "Changes")),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        if tab(ui, of, name) {
                            settings.listed = of;
                            self.search.list(false);
                        }
                    }
                    if self.search.found().is_some() && tab(ui, Listed::Found, "Found") {
                        self.search.list(true);
                    }
                });
                if let Some(changes) = &self.changes
                    && self.listed(settings) == Listed::Changes
                {
                    changes_list::heading(ui, tree, self.view.folder(), changes, news);
                }
                let before = settings.sort;
                settings.sort.draw(ui);
                if settings.sort != before {
                    self.list.reveal_selected();
                }
                let of = list::Of {
                    view: &self.view,
                    listed: self.listed(settings),
                    sort: settings.sort,
                    is_scanning: self.is_scanning,
                    search: &self.search,
                    changes: self.changes.as_ref(),
                };
                self.list.draw(ui, tree, of, settings, news)
            });
        settings.list_width = panel.response.rect.width().round() as u16;
        panel.inner
    }

    pub(super) fn click_row(&mut self, tree: &Tree, listed: Listed, click: Click, node: NodeId) {
        match click {
            Click::Toggle => self.view.selection.toggle(tree, node),
            Click::Run => self.list.select_run(tree, &mut self.view, listed, node),
            Click::Menu if self.view.selection.keeps(tree, node) => {}
            Click::Menu | Click::Plain => self.view.select(Some(node)),
        }
    }
}
