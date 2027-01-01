//! The map itself: laying it out, painting it, and the pointer on it.

use std::time::SystemTime;

use eframe::egui::{Sense, Ui};

use super::{REDRAW_EVERY, Window, Wish};
use crate::details;
use crate::disk::Disk;
use crate::item_menu;
use crate::layout::{self, Block, Content, Rect, Rest, Style};
use crate::list::Click;
use crate::map::{self, Emphasis, Screen};
use crate::settings::Settings;
use crate::tree::{NodeId, Tree};

/// The blocks for one folder at one window size, kept until either changes or,
/// during a scan, for [`REDRAW_EVERY`].
pub(super) struct LaidOut {
    pub(super) folder: NodeId,
    pub(super) shows_rest: bool,
    /// Of the search, if there is one.
    pub(super) version: Option<u64>,
    pub(super) area: Rect,
    pub(super) style: Style,
    pub(super) blocks: Vec<Block>,
    pub(super) time: f64,
}

/// What the map is drawn from, besides the tree.
pub(super) struct Look<'a> {
    /// The item under the pointer in the list.
    pub(super) pointed: Option<NodeId>,
    pub(super) rests: &'a [Rest],
    pub(super) settings: &'a Settings,
    pub(super) now: SystemTime,
    pub(super) disk: &'static dyn Disk,
    pub(super) is_working: bool,
}

impl Window {
    pub(super) fn map(&mut self, ui: &mut Ui, tree: &Tree, look: &Look<'_>) -> Option<Wish> {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let screen = Screen {
            origin: rect.min,
            pixels_per_point: ui.pixels_per_point(),
        };
        let line = screen.pixels_per_point.round().max(1.0);
        let area = Rect {
            x: 0,
            y: 0,
            // Leaves room for the last block's outline.
            w: (rect.width() * screen.pixels_per_point - line) as i32,
            h: (rect.height() * screen.pixels_per_point - line) as i32,
        };
        let style = Style::CLASSIC.scaled(screen.pixels_per_point);
        self.lay_out(tree, area, style, look.rests, ui.input(|input| input.time));
        let blocks = self
            .laid_out
            .as_ref()
            .map_or(&[][..], |laid_out| &laid_out.blocks);
        let painter = ui.painter_at(rect);
        let (selection, by) = (&self.view.selection, look.settings.colour_by);
        let emphasis = match (self.search.only(), self.search.found()) {
            (Some(found), _) => Emphasis::Only(found),
            (None, Some(found)) => Emphasis::Among(found),
            (None, None) => Emphasis::Everything,
        };
        map::paint(&painter, &screen, tree, blocks, selection, by, emphasis);
        if let Some(node) = look.pointed {
            map::paint_outline(&painter, &screen, blocks, node);
        }

        let under_pointer = response.hover_pos().and_then(|point| {
            let (x, y) = screen.pixel_at(point);
            Some(layout::block_at(blocks, x, y)?.content)
        });
        self.hovered_rest = match under_pointer {
            Some(Content::Rest(rest)) => Some(rest),
            _ => None,
        };
        let under_pointer = under_pointer.and_then(Content::node);
        let hovered = under_pointer.or(look.pointed);
        if std::mem::replace(&mut self.hovered, hovered) != hovered {
            // What is said about it was drawn before this was known.
            ui.ctx().request_repaint();
        }
        if let Some(node) = under_pointer
            && look.settings.shows_details
        {
            details::show(&response, tree, node, look.now);
        }
        let click = Click::of(&response);
        if let Some(click) = click {
            self.click_block(tree, click, under_pointer);
        }
        if response.double_clicked() && matches!(click, Some(Click::Plain)) {
            self.view.zoom_in(tree);
        }
        {
            let can_scan = !look.is_working;
            item_menu::show(&response, tree, &self.targets(tree), look.disk, can_scan)
        }
    }

    fn lay_out(&mut self, tree: &Tree, area: Rect, style: Style, rests: &[Rest], time: f64) {
        let folder = self.view.folder();
        let only = self.search.only();
        let version = self.search.found().map(|_| self.search.version());
        let is_current = self.laid_out.as_ref().is_some_and(|laid_out| {
            let is_due = laid_out.blocks.is_empty() || time - laid_out.time >= REDRAW_EVERY;
            laid_out.folder == folder
                && laid_out.shows_rest != rests.is_empty()
                && laid_out.version == version
                && laid_out.area == area
                && laid_out.style == style
                && !(self.is_scanning && is_due)
        });
        if !is_current {
            self.laid_out = Some(LaidOut {
                folder,
                shows_rest: !rests.is_empty(),
                area,
                style,
                blocks: match only {
                    Some(found) => layout::only_found(tree, folder, area, &style, found),
                    None => {
                        let found = self.search.found();
                        layout::whole_disk(tree, folder, area, &style, rests, found)
                    }
                },
                version,
                time,
            });
        }
    }

    /// The same on the map, where there is no order for a run to go by.
    fn click_block(&mut self, tree: &Tree, click: Click, node: Option<NodeId>) {
        match (click, node) {
            (Click::Toggle | Click::Run, Some(node)) => self.view.selection.toggle(tree, node),
            // Just missed, which shouldn't lose the rest.
            (Click::Toggle | Click::Run, None) => {}
            (Click::Menu, Some(node)) if self.view.selection.keeps(tree, node) => {}
            (Click::Menu | Click::Plain, node) => self.view.select(node),
        }
        self.list.reveal_selected();
    }
}
