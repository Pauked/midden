//! The lines at the bottom: what the colours mean, and what is under the
//! pointer or going on.

use eframe::egui::{self, Sense, Ui};

use super::{News, Window};
use crate::colour::{self, ColourBy};
use crate::rest;
use crate::size;
use crate::tree::{NodeId, Tree};

impl Window {
    /// `true` if it is asked to stop.
    pub(super) fn status(&self, ui: &mut Ui, tree: &Tree, news: &News) -> bool {
        let files = format!("{} files", size::count(tree.files()));
        let mut stops = false;
        ui.horizontal(|ui| {
            if let Some(problem) = &news.problem {
                ui.colored_label(ui.visuals().error_fg_color, problem);
                ui.separator();
            }
            if let Some(progress) = &news.progress {
                ui.label(progress);
                stops = news.can_stop && ui.small_button("Stop").clicked();
                ui.separator();
            }
            let is_several = self.view.selection.is_several();
            if is_several {
                let nodes = self.view.selection.outermost(tree);
                let bytes = nodes.iter().map(|&node| tree.size(node)).sum();
                let count = size::count(nodes.len() as u64);
                ui.strong(format!("{count} selected  ·  {}", size::format(bytes)));
                if self.hovered.is_some() || self.hovered_rest.is_some() {
                    ui.separator();
                }
            }
            let selected = self.view.selected().filter(|_| !is_several);
            let hovered = match selected {
                Some(_) if self.is_by_keys => None,
                _ => self.hovered,
            };
            if let Some(rest) = self.hovered_rest.filter(|_| !self.is_by_keys) {
                ui.label(rest::explain(rest));
            } else if let Some(node) = hovered.or(selected) {
                ui.label(describe(tree, node));
            } else if !self.is_scanning && !is_several {
                let mut parts = vec![files];
                if self.unreadable > 0 {
                    parts.push(format!(
                        "{} items could not be read",
                        size::count(self.unreadable as u64)
                    ));
                }
                if let Some(space) = news.space
                    && let missed = rest::not_found(tree, space, news.trashed)
                    && missed > 0
                {
                    parts.push(format!("{} not in this scan", size::format(missed)));
                }
                ui.label(parts.join(", "));
            }
        });
        stops
    }
}

/// What the colours mean.
pub(super) fn legend(ui: &mut Ui, by: ColourBy) {
    egui::Panel::bottom("legend").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (name, colour) in colour::legend(by) {
                let size = egui::vec2(12.0, 12.0);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(rect, 0.0, colour);
                ui.label(name);
                ui.add_space(8.0);
            }
        });
    });
}

fn describe(tree: &Tree, node: NodeId) -> String {
    let size = size::format(tree.size(node));
    format!("{}  ·  {size}", tree.path(node).display())
}
