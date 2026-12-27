//! What is said about a file or folder when the pointer rests on it.

use std::path::Path;
use std::time::SystemTime;

use eframe::egui::{Response, Ui};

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
