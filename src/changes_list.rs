//! The list of what has changed since the last scan.

use std::path::{Path, PathBuf};

use eframe::egui::{Color32, Ui};

use crate::changes::{Change, Changes, Kind, Total};
use crate::date;
use crate::size;
use crate::sort::{Sort, compare_names};
use crate::tree::{NodeId, Tree};
use crate::window::News;

/// As many as there are biggest files.
const MOST: usize = 100;
const GROWN: Color32 = Color32::from_rgb(0xe0, 0x50, 0x40);
const SHRUNK: Color32 = Color32::from_rgb(0x30, 0xa0, 0x60);

pub struct Row {
    /// Its place in the scan on show, unless it has gone.
    pub node: Option<NodeId>,
    pub name: String,
    pub grown: i64,
    /// What happened to it and the folder it is in, which is the second line.
    pub about: String,
    pub is_folder: bool,
}

impl Row {
    #[must_use]
    pub fn colour(&self) -> Color32 {
        if self.grown < 0 { SHRUNK } else { GROWN }
    }
}

/// The largest changes in a folder, in the order asked for.
#[must_use]
pub fn rows(tree: &Tree, folder: NodeId, changes: &Changes, sort: Sort) -> Vec<Row> {
    let below = below(tree, folder);
    let root = tree.path(tree.root());
    let mut list: Vec<(Change, Option<NodeId>)> = changes
        .list(&below, MOST)
        .into_iter()
        .map(|change| {
            let node = tree.node_at(&root.join(&change.path));
            let is_there = change.kind != Kind::Gone;
            (change, node.filter(|_| is_there))
        })
        // Moved to the Trash since the scan.
        .filter(|(change, node)| node.is_some() || change.kind == Kind::Gone)
        .collect();
    let by_name = |a: &Change, b: &Change| {
        let name = |change: &Change| change.path.file_name().unwrap_or_default().to_owned();
        compare_names(&name(a), &name(b)).then_with(|| a.path.cmp(&b.path))
    };
    match sort {
        // As they are.
        Sort::LargestFirst => {}
        Sort::SmallestFirst => list.reverse(),
        Sort::Name => list.sort_by(|(a, _), (b, _)| by_name(a, b)),
        Sort::NameReversed => list.sort_by(|(a, _), (b, _)| by_name(b, a)),
    }
    list.into_iter()
        .map(|(change, node)| {
            let inside = change.path.strip_prefix(&below).unwrap_or(&change.path);
            Row {
                node,
                name: Path::new(change.path.file_name().unwrap_or_default())
                    .display()
                    .to_string(),
                grown: change.grown,
                about: about(change.kind, inside.parent().unwrap_or(Path::new(""))),
                is_folder: change.is_folder,
            }
        })
        .collect()
}

fn about(kind: Kind, folder: &Path) -> String {
    let what = match kind {
        Kind::New => "New",
        Kind::Gone => "Gone",
        Kind::Changed => "",
    };
    match (what, folder.display().to_string()) {
        (what, folder) if folder.is_empty() => what.to_owned(),
        ("", folder) => folder,
        (what, folder) => format!("{what}  ·  {folder}"),
    }
}

/// Says what it all comes to.
pub fn heading(ui: &mut Ui, tree: &Tree, folder: NodeId, changes: &Changes, news: &News) {
    let since = date::format(changes.since(), news.now);
    // They are of the last scan, which may have been of one folder only.
    let scanned = news.parts.last().map(|part| part.path.as_path());
    let on_show = tree.path(folder);
    let only = scanned.filter(|scanned| !on_show.starts_with(scanned));
    let name = |path: &Path| {
        let name = path.file_name().unwrap_or(path.as_os_str());
        name.to_string_lossy().into_owned()
    };
    if let Some(only) = only.filter(|only| !only.starts_with(&on_show)) {
        ui.label(format!(
            "Only {} has been scanned since {since}",
            name(only)
        ));
        return;
    }
    let text = match changes.total(&below(tree, folder)) {
        Total::IsNew => format!("This folder is new since {since}"),
        Total::Unchanged => format!("Nothing here has changed since {since}"),
        Total::Changed(grown) => format!("{} since {since}", size::change(grown)),
    };
    let only = only.map_or_else(String::new, |only| format!(", in {} only", name(only)));
    ui.label(format!("{text}{only}"));
}

/// Where a folder is, from the one that was scanned.
fn below(tree: &Tree, folder: NodeId) -> PathBuf {
    let path = tree.path(folder);
    let below = path.strip_prefix(tree.name(tree.root()));
    below.map(Path::to_owned).unwrap_or_default()
}
