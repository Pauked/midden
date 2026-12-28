//! What is said about a file or folder: beside the pointer when that rests on it,
//! and above the list.

use std::path::Path;
use std::time::SystemTime;

use eframe::egui::{Label, Response, RichText, TextStyle, Ui};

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

/// The most there is to say: the name and what [`lines`] gives for a folder.
const MOST_LINES: f32 = 4.0;

/// Always as tall, whatever there is to say, so that the list stays where it is.
/// `name` is what to call the folder that was scanned.
pub fn above_list(ui: &mut Ui, tree: &Tree, node: NodeId, name: &str, now: SystemTime) {
    let line = ui.text_style_height(&TextStyle::Body) + ui.spacing().item_spacing.y;
    let height = MOST_LINES * line;
    let own_name = tree.name(node).to_string_lossy();
    let name = match tree.parent(node) {
        Some(_) => &*own_name,
        None => name,
    };
    ui.vertical(|ui| {
        ui.set_min_height(height);
        ui.add(Label::new(RichText::new(name).strong()).truncate());
        for line in lines(tree, node, now) {
            ui.add(Label::new(line).truncate());
        }
    });
    ui.separator();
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
    let modified = tree
        .modified(node)
        .map(|time| date::from_seconds(time, now));
    if tree.is_folder(node) {
        lines.push(format!("{} files", size::count(tree.files_in(node))));
        lines.extend(modified.map(|date| format!("Newest file changed {date}")));
    } else {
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
