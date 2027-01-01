//! What is said about a file or folder: beside the pointer when that rests on it,
//! and above the list.

use std::path::Path;
use std::time::SystemTime;

use eframe::egui::{Frame, Label, Margin, Response, RichText, TextStyle, Ui};

use crate::date;
use crate::size;
use crate::tree::{NodeId, Tree};

pub fn show(response: &Response, tree: &Tree, node: NodeId, now: SystemTime) {
    response
        .clone()
        .on_hover_ui_at_pointer(|ui| draw(ui, tree, node, now));
}

fn draw(ui: &mut Ui, tree: &Tree, node: NodeId, now: SystemTime) {
    ui.set_max_width(320.0);
    ui.strong(tree.name(node).to_string_lossy());
    for line in lines(tree, node, now) {
        ui.label(line);
    }
}

/// The most there is to say about one thing: its name and [`lines`] of a folder.
const MOST_LINES: f32 = 4.0;

/// All that was scanned, called `name`, and under it `node`. Always as tall,
/// whatever there is to say, so that the list stays where it is.
pub fn above_list(ui: &mut Ui, tree: &Tree, node: NodeId, name: &str, now: SystemTime) {
    let root = tree.root();
    Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(4.0)
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let [size, files] = [tree.size(root), tree.files_in(root)];
            let total = format!("{}, {} files", size::format(size), size::count(files));
            heading(ui, name);
            ui.add(Label::new(total).truncate());
            // There from the start, so that nothing moves when a scan finds one.
            let newest = newest(tree, root, now).unwrap_or_default();
            ui.add(Label::new(newest).truncate());
        });

    let line = ui.text_style_height(&TextStyle::Body) + ui.spacing().item_spacing.y;
    let margin = Margin::symmetric(6, 2);
    Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_min_height(MOST_LINES * line);
            if node == root {
                ui.add(Label::new(RichText::new(NOTHING).weak()).truncate());
                return;
            }
            heading(ui, &tree.name(node).to_string_lossy());
            for line in lines(tree, node, now) {
                ui.add(Label::new(line).truncate());
            }
        });
    });
    ui.separator();
}

/// Instead of saying the same about what was scanned twice.
const NOTHING: &str = "Point at something, or select it";

fn heading(ui: &mut Ui, name: &str) {
    ui.add(Label::new(RichText::new(name).strong()).truncate());
}

fn newest(tree: &Tree, folder: NodeId, now: SystemTime) -> Option<String> {
    let time = tree.modified(folder)?;
    Some(format!(
        "Newest file changed {}",
        date::from_seconds(time, now)
    ))
}

fn lines(tree: &Tree, node: NodeId, now: SystemTime) -> Vec<String> {
    let mut lines = Vec::new();
    let size = size::format(tree.size(node));
    lines.push(match tree.parent(node) {
        Some(parent) => {
            let share = share(tree.size(node), tree.size(parent));
            // The root is named by its full path, which for the main disk is `/`.
            let name = Path::new(tree.name(parent)).file_name();
            let name = name.map_or("the drive".into(), |name| name.to_string_lossy());
            format!("{size}, {share} of {name}")
        }
        None => size,
    });
    if tree.is_folder(node) {
        lines.push(format!("{} files", size::count(tree.files_in(node))));
        lines.extend(newest(tree, node, now));
    } else {
        let modified = tree.modified(node);
        let modified = modified.map(|time| date::from_seconds(time, now));
        lines.extend(modified.map(|date| format!("Changed {date}")));
    }
    lines
}

fn share(part: u64, whole: u64) -> String {
    let percent = u128::from(part) * 100 / u128::from(whole.max(1));
    match percent {
        0 => "less than 1%".to_owned(),
        percent => format!("{percent}%"),
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::lines;
    use crate::tree::Tree;

    #[test]
    fn a_folder_says_its_share_its_files_and_the_newest() {
        let mut tree = Tree::new("/disk");
        let films = tree.add_folder(tree.top(), "films");
        for (name, size, changed) in [("new", 200, 1_793_437_500), ("old", 100, 5)] {
            let file = tree.add_file(films, name, size);
            tree.set_modified(file, changed);
        }
        tree.add_file(tree.top(), "note", 100);
        let said = lines(&tree, films.node(), SystemTime::UNIX_EPOCH);
        assert_eq!(said[..2], ["300 bytes, 75% of disk", "2 files"]);
        assert!(said[2].starts_with("Newest file changed 31 October 2026"));
    }

    #[test]
    fn a_date_that_is_not_known_is_left_out() {
        let mut tree = Tree::new("/disk");
        tree.add_file(tree.top(), "big", 1_000);
        let file = tree.add_file(tree.top(), "note", 5);
        let said = lines(&tree, file, SystemTime::UNIX_EPOCH);
        assert_eq!(said, ["5 bytes, less than 1% of disk"]);
    }
}
