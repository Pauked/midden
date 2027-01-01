//! What was scanned, and the path from there to the folder on show. Each part
//! is a way back up, and has the same menu as an item on the map.

use std::path::Path;

use eframe::egui::{Align, Button, CursorIcon, Label, Layout, Response, RichText, ScrollArea, Ui};

use crate::date;
use crate::icon::Icon;
use crate::item_menu;
use crate::keys::Command;
use crate::parts::Part;
use crate::records_window::duration;
use crate::size;
use crate::toolbar::{self, ROOM_FOR_WORDS};
use crate::tree::{NodeId, Tree};
use crate::window::{News, Wish};

/// The same whatever is in it, so the map stays put.
const HEIGHT: f32 = 24.0;

/// What was clicked.
#[derive(Default)]
pub struct Picked {
    /// A part of the path.
    pub folder: Option<NodeId>,
    /// Something in its menu, the date of the scan, or the button beside that.
    pub wish: Option<Wish>,
}

pub fn draw(ui: &mut Ui, tree: &Tree, folder: NodeId, news: &News) -> Picked {
    ui.allocate_ui_with_layout(
        [ui.available_width(), HEIGHT].into(),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.set_height(HEIGHT);
            let has_words = ui.available_width() >= ROOM_FOR_WORDS;
            let is_scanned = !news.scanned.is_empty();
            if is_scanned {
                newer_parts(ui, &tree.path(folder), news);
            }
            let asks_for_history = is_scanned && scan_date(ui, &news.scanned);
            let asks_to_scan = is_scanned && scan_again(ui, news, has_words);
            if let Some(space) = news.space {
                ui.add_space(8.0);
                ui.label(format!(
                    "{} free of {}",
                    size::format(space.free),
                    size::format(space.total)
                ));
            }
            let from_left = Layout::left_to_right(Align::Center);
            let mut picked = ui
                .with_layout(from_left, |ui| parts(ui, tree, folder, news))
                .inner;
            if asks_for_history {
                picked.wish = Some(Wish::ScanHistory);
            }
            if asks_to_scan {
                picked.wish = Some(Wish::Refresh);
            }
            picked
        },
    )
    .inner
}

/// When the scan was made. `true` when it is clicked, to see the others.
fn scan_date(ui: &mut Ui, scanned: &str) -> bool {
    let button = Button::new(RichText::new(scanned).weak()).frame_when_inactive(false);
    ui.add(button)
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Show the scan history")
        .clicked()
}

/// What is on show that is newer than the whole scan, if anything is.
fn newer_parts(ui: &mut Ui, folder: &Path, news: &News) {
    let about = |part: &Part| {
        let name = part.path.file_name().unwrap_or(part.path.as_os_str());
        let date = date::format(part.time, news.now);
        format!("{} {date}", name.to_string_lossy())
    };
    let parts: Vec<&Part> = match news.parts.holding(folder) {
        Some(part) => vec![part],
        None => news.parts.inside(folder).collect(),
    };
    let text = match parts[..] {
        [] => return,
        [part] => shortened(&about(part)),
        _ => format!("{} folders since", parts.len()),
    };
    let all: Vec<String> = parts.iter().map(|part| about(part)).collect();
    let hint = format!("Scanned again since:\n{}", all.join("\n"));
    ui.add(Label::new(RichText::new(text).weak()))
        .on_hover_text(hint);
    ui.weak("·");
}

/// With the middle left out if it is long, so that the date stays.
fn shortened(text: &str) -> String {
    const MOST: usize = 44;
    let letters: Vec<char> = text.chars().collect();
    if letters.len() <= MOST {
        return text.to_owned();
    }
    let (start, end) = (&letters[..MOST / 3], &letters[letters.len() - MOST / 2..]);
    format!("{}…{}", String::from_iter(start), String::from_iter(end))
}

/// The button for a new scan. It says how long that may take, as nothing is
/// asked first: the map stays as it is until the scan ends, and it can be stopped.
fn scan_again(ui: &mut Ui, news: &News, has_words: bool) -> bool {
    let took = news.last_took.map(duration);
    let took = took.map_or(String::new(), |took| format!(". The last scan took {took}"));
    let button = toolbar::Button {
        icon: Icon::Again,
        name: "Scan Again",
        command: Command::Refresh,
        has_words,
        is_on: None,
        hint: Some(format!("Scan all of {} again{took}", news.name)),
    };
    ui.add_enabled(!news.is_working, button).clicked()
}

fn parts(ui: &mut Ui, tree: &Tree, folder: NodeId, news: &News) -> Picked {
    let root = tree.root();
    let heading = ui.add(Button::new(RichText::new(&news.name).heading().strong()).frame(false));
    let heading = heading.on_hover_text(tree.path(root).display().to_string());
    let mut picked = Picked::default();
    picked.note(&heading, tree, root, news);

    let mut below: Vec<NodeId> = std::iter::successors(Some(folder), |&node| tree.parent(node))
        .filter(|&node| node != root)
        .collect();
    below.reverse();
    // A path too long for the window keeps its end in sight.
    let path = ScrollArea::horizontal().stick_to_right(true);
    path.show(ui, |ui| {
        for node in below {
            ui.weak("›");
            let name = tree.name(node).to_string_lossy();
            let text = RichText::new(name);
            let text = if node == folder { text.strong() } else { text };
            let part = ui.add(Button::new(text).frame(false));
            picked.note(&part, tree, node, news);
        }
        ui.label(format!("·  {}", size::format(tree.size(folder))));
    });
    picked
}

impl Picked {
    fn note(&mut self, part: &Response, tree: &Tree, node: NodeId, news: &News) {
        if part.clicked() {
            self.folder = Some(node);
        }
        if let Some(wish) = item_menu::show(part, tree, &[node], news.disk, !news.is_working) {
            self.wish = Some(wish);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::shortened;

    #[test]
    fn a_long_name_keeps_its_date() {
        let short = "films 1 January, 15:00";
        assert_eq!(shortened(short), short);
        let long = format!("{} 1 January, 15:00", "é".repeat(200));
        let text = shortened(&long);
        assert!(text.starts_with('é') && text.ends_with(" 1 January, 15:00"));
        assert!(text.chars().count() < 44);
    }
}
