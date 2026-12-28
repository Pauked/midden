//! What is in the folder on show, as a list beside the map. It names even the
//! files the map has no room for.

use std::collections::HashSet;
use std::time::SystemTime;

use eframe::egui::{
    Align2, Color32, FontId, Id, Rect, Response, ScrollArea, Sense, Shape, TextStyle, TextWrapMode,
    Ui, WidgetInfo, WidgetText, accesskit::Role, pos2, vec2,
};

use crate::biggest;
use crate::colour;
use crate::details;
use crate::disk::Disk;
use crate::find::Found;
use crate::item_menu;
use crate::search::Search;
use crate::settings::{Listed, Settings};
use crate::size;
use crate::sort::Sort;
use crate::tree::{NodeId, Tree};
use crate::view::View;
use crate::window::{News, REDRAW_EVERY, Wish};

const ROW_HEIGHT: f32 = 20.0;
/// With a second line, for the folder a file is in.
const TALL_ROW_HEIGHT: f32 = 36.0;
const MOST_BIGGEST: usize = 100;
const MOST_FOUND: usize = 1000;
/// Room for the triangle that marks a folder.
const MARK_WIDTH: f32 = 16.0;

#[derive(Default)]
pub struct List {
    order: Option<Order>,
    /// Whether to scroll to the selected row when next drawn.
    reveals_selected: bool,
}

/// What to list, and from where.
#[derive(Clone, Copy)]
pub struct Of<'a> {
    pub view: &'a View,
    pub listed: Listed,
    pub sort: Sort,
    pub is_scanning: bool,
    pub search: &'a Search,
}

impl Of<'_> {
    /// What was found, if that is what is listed.
    fn found(&self) -> Option<&Found> {
        self.search.found().filter(|_| self.listed == Listed::Found)
    }
}

/// What is listed, in order. Kept, because sorting a very full
/// folder for every frame would be slow.
struct Order {
    folder: NodeId,
    listed: Listed,
    /// Of the search, if it is of what was found.
    version: Option<u64>,
    sort: Sort,
    items: Vec<NodeId>,
    time: f64,
}

/// How an item was clicked.
#[derive(Clone, Copy)]
pub enum Click {
    Plain,
    /// With Command, to add it to what is selected or take it away.
    Toggle,
    /// With Shift, to select everything up to it.
    Run,
    /// With two fingers, for its menu.
    Menu,
}

impl Click {
    #[must_use]
    pub fn of(response: &Response) -> Option<Self> {
        let held = response.ctx.input(|input| input.modifiers);
        if response.secondary_clicked() {
            Some(Self::Menu)
        } else if !response.clicked() {
            None
        } else if held.command {
            Some(Self::Toggle)
        } else if held.shift {
            Some(Self::Run)
        } else {
            Some(Self::Plain)
        }
    }
}

/// What the pointer is doing in the list.
#[derive(Default)]
pub struct Pointer {
    pub on: Option<NodeId>,
    pub click: Option<Click>,
    pub double_clicked: bool,
    /// What was picked from an item's menu.
    pub wish: Option<Wish>,
}

impl List {
    pub fn reveal_selected(&mut self) {
        self.reveals_selected = true;
    }

    /// The item `steps` below the marked one, or above it if negative, staying
    /// within the list. The first item if none is marked.
    pub fn step(&mut self, ui: &Ui, tree: &Tree, of: Of<'_>, steps: isize) -> Option<NodeId> {
        self.put_in_order(ui, tree, of);
        let items = &self.order.as_ref()?.items;
        let marked = marked(tree, of.view, of.listed);
        let next = match items.iter().position(|&item| Some(item) == marked) {
            Some(index) => index.saturating_add_signed(steps).min(items.len() - 1),
            None => 0,
        };
        items.get(next).copied()
    }

    /// Selects everything from where the last run started to `last`.
    pub fn select_run(&self, tree: &Tree, view: &mut View, listed: Listed, last: NodeId) {
        // As it was last drawn, so that it can't have changed under the pointer.

        let items = self.order.as_ref().map_or(&[][..], |order| &order.items);
        let find = |node: NodeId| items.iter().position(|&item| item == node);
        let start = view.selection.start();
        let start = start.and_then(|node| listed_as(tree, view.folder(), listed, node));
        let ends = start.and_then(|start| Some((start, find(start)?, find(last)?)));
        match ends {
            Some((start, from, to)) => {
                let run = &items[from.min(to)..=from.max(to)];
                view.selection.run(start, run, last);
            }
            None => view.select(Some(last)),
        }
    }

    /// Sorts again when next drawn.
    pub fn refresh(&mut self) {
        self.order = None;
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        tree: &Tree,
        of: Of<'_>,
        settings: &Settings,
        news: &News,
    ) -> Pointer {
        let folder = of.view.folder();
        self.put_in_order(ui, tree, of);
        let items = self.order.as_ref().map_or(&[][..], |order| &order.items);
        let marked = marked(tree, of.view, of.listed);
        let selection = &of.view.selection;
        let all_marked: HashSet<NodeId> = selection
            .iter()
            .filter_map(|node| listed_as(tree, folder, of.listed, node))
            .collect();
        let several = match selection.is_several() {
            true => selection.outermost(tree),
            false => Vec::new(),
        };
        let row_height = match of.listed {
            Listed::Folder => ROW_HEIGHT,
            Listed::Biggest | Listed::Found => TALL_ROW_HEIGHT,
        };
        let reveal = std::mem::take(&mut self.reveals_selected)
            .then(|| items.iter().position(|&item| Some(item) == marked))
            .flatten();

        let mut pointer = Pointer::default();
        ScrollArea::vertical()
            // Each folder starts at its top.
            .id_salt((folder, of.listed as u8))
            .auto_shrink(false)
            .show_viewport(ui, |ui, visible| {
                ui.set_height(items.len() as f32 * row_height);
                let area = ui.max_rect();
                let row = |index: usize| {
                    let corner = pos2(area.left(), area.top() + index as f32 * row_height);
                    Rect::from_min_size(corner, vec2(area.width(), row_height))
                };
                if let Some(index) = reveal {
                    ui.scroll_to_rect(row(index), None);
                }
                // Only the rows in sight, so a very full folder costs no more.
                let first = (visible.top() / row_height).floor() as usize;
                let last = (visible.bottom() / row_height).ceil() as usize;
                let depth = tree.depth(folder);
                let whole = match of.found() {
                    Some(found) => found.size(tree, folder),
                    None => tree.size(folder),
                };
                let in_sight = items.iter().enumerate().take(last).skip(first);
                for (index, &item) in in_sight {
                    let share = tree.size(item) as f32 / whole.max(1) as f32;
                    let look = Look {
                        rect: row(index),
                        bar: colour::of(tree, item, depth, settings.colour_by),
                        share,
                        disk: news.disk,
                        is_marked: all_marked.contains(&item),
                        several: selection.contains(item).then_some(&*several),
                        place: (of.listed != Listed::Folder).then(|| place(tree, folder, item)),
                        details: settings.shows_details.then_some(news.now),
                    };
                    draw_row(ui, tree, item, &look, &mut pointer);
                }
            });
        pointer
    }

    fn put_in_order(&mut self, ui: &Ui, tree: &Tree, of: Of<'_>) {
        let folder = of.view.folder();
        let time = ui.input(|input| input.time);
        let version = of.found().map(|_| of.search.version());
        let is_current = self.order.as_ref().is_some_and(|order| {
            let is_due = order.items.is_empty() || time - order.time >= REDRAW_EVERY;
            order.folder == folder
                && order.listed == of.listed
                && order.version == version
                && order.sort == of.sort
                && !(of.is_scanning && is_due)
        });
        if !is_current {
            // Of the biggest and what is found, only the largest are listed,
            // whatever order they are then in.
            let mut items = match of.listed {
                Listed::Folder => tree.children(folder).to_vec(),
                Listed::Biggest => biggest::files(tree, folder, MOST_BIGGEST),
                Listed::Found => of
                    .found()
                    .map_or_else(Vec::new, |found| found.largest(tree, folder, MOST_FOUND)),
            };
            of.sort.sort(tree, &mut items);
            self.order = Some(Order {
                folder,
                listed: of.listed,
                version,
                sort: of.sort,
                items,
                time,
            });
        }
    }
}

/// The listed item that is selected, or holds what is.
pub fn marked(tree: &Tree, view: &View, listed: Listed) -> Option<NodeId> {
    listed_as(tree, view.folder(), listed, view.selected()?)
}

/// The listed item that is `node`, or holds it.
fn listed_as(tree: &Tree, folder: NodeId, listed: Listed, node: NodeId) -> Option<NodeId> {
    match listed {
        Listed::Folder => tree.item_holding(folder, node),
        Listed::Biggest | Listed::Found => Some(node),
    }
}

/// The folder a file is in, starting from the one on show.
fn place(tree: &Tree, folder: NodeId, file: NodeId) -> String {
    let path = tree.path(tree.parent(file).unwrap_or(folder));
    let below = path.strip_prefix(tree.path(folder)).unwrap_or(&path);
    below.display().to_string()
}

struct Look<'a> {
    rect: Rect,
    /// Everything selected, if this is part of it.
    several: Option<&'a [NodeId]>,
    bar: Color32,
    /// How much of the folder this item is, from 0 to 1.
    share: f32,
    is_marked: bool,
    /// The folder it is in, on a second line.
    place: Option<String>,
    disk: &'static dyn Disk,
    /// The date to go by, if there is more to say about it.
    details: Option<SystemTime>,
}

fn draw_row(ui: &Ui, tree: &Tree, item: NodeId, look: &Look<'_>, pointer: &mut Pointer) {
    let rect = look.rect;
    let response = ui.interact(rect, Id::unique(("row", item)), Sense::click());
    let name = tree.name(item).to_string_lossy();
    let size = size::format(tree.size(item));
    response.widget_info(|| {
        WidgetInfo::selected(
            Role::Button,
            true,
            look.is_marked,
            match &look.place {
                Some(place) if !place.is_empty() => format!("{name}, {size}, in {place}"),
                _ => format!("{name}, {size}"),
            },
        )
    });
    if response.hovered() {
        pointer.on = Some(item);
        pointer.click = Click::of(&response);
        let is_plain = matches!(pointer.click, Some(Click::Plain));
        pointer.double_clicked = is_plain && response.double_clicked();
    }

    if let Some(now) = look.details {
        details::show(&response, tree, item, now);
    }
    let nodes = look.several.filter(|several| !several.is_empty());
    let nodes = nodes.unwrap_or(std::slice::from_ref(&item));
    if let Some(wish) = item_menu::show(&response, tree, nodes, look.disk) {
        pointer.wish = Some(wish);
    }

    let visuals = ui.visuals();
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if look.is_marked {
        painter.rect_filled(rect, 0.0, visuals.selection.bg_fill);
    } else if response.hovered() {
        painter.rect_filled(rect, 0.0, visuals.widgets.hovered.weak_bg_fill);
    }
    let bar = rect.shrink2(vec2(0.0, 2.0));
    painter.rect_filled(
        bar.with_max_x(bar.left() + bar.width() * look.share.min(1.0)),
        0.0,
        look.bar.gamma_multiply(0.35),
    );

    let colour = if look.is_marked {
        visuals.strong_text_color()
    } else {
        visuals.text_color()
    };
    let middle = match look.place {
        Some(_) => rect.top() + ROW_HEIGHT / 2.0,
        None => rect.center().y,
    };
    if tree.is_folder(item) {
        let left = rect.left() + 5.0;
        let triangle = vec![
            pos2(left, middle - 4.0),
            pos2(left + 6.0, middle),
            pos2(left, middle + 4.0),
        ];
        painter.add(Shape::convex_polygon(triangle, colour, (0.0, colour)));
    }
    let font: FontId = TextStyle::Body.resolve(ui.style());
    let size_text = painter.text(
        pos2(rect.right() - 4.0, middle),
        Align2::RIGHT_CENTER,
        size,
        font,
        colour,
    );
    let left = rect.left() + MARK_WIDTH;
    let galley = WidgetText::from(name.into_owned()).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        size_text.left() - 8.0 - left,
        TextStyle::Body,
    );
    painter.galley(pos2(left, middle - galley.size().y / 2.0), galley, colour);
    if let Some(place) = &look.place {
        let galley = WidgetText::from(place).into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            rect.right() - 4.0 - left,
            TextStyle::Small,
        );
        let colour = if look.is_marked {
            colour
        } else {
            visuals.weak_text_color()
        };
        painter.galley(pos2(left, middle + 8.0), galley, colour);
    }
}
