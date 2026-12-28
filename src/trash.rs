//! The question before anything is moved to the Trash.

use std::path::PathBuf;

use eframe::egui::{Id, Modal, Ui};

use crate::size;
use crate::tree::{NodeId, Tree};
use crate::words;

const MOST_NAMED: usize = 5;

/// Asks before anything is moved.
pub struct Question {
    pub paths: Vec<PathBuf>,
    title: String,
    /// The largest of them.
    lines: Vec<String>,
    holds: String,
}

impl Question {
    #[must_use]
    pub fn new(tree: &Tree, nodes: &[NodeId], scanned: Option<&str>) -> Self {
        let size = size::format(nodes.iter().map(|&node| tree.size(node)).sum());
        let files: u64 = nodes.iter().map(|&node| tree.files_in(node)).sum();
        let mut holds = if nodes.iter().any(|&node| tree.is_folder(node)) || nodes.len() > 1 {
            format!("{size} in {} files", size::count(files))
        } else {
            size
        };
        // It may hold more by now.
        if let Some(date) = scanned {
            holds = format!("{holds}, when scanned {date}");
        }
        Self {
            paths: nodes.iter().map(|&node| tree.path(node)).collect(),
            title: format!("Move {} to the {}?", name_them(tree, nodes), words::trash()),
            lines: name_largest(tree, nodes),
            holds,
        }
    }

    /// The answer, once there is one.
    pub fn draw(&self, ui: &Ui) -> Option<bool> {
        let modal = Modal::new(Id::unique("trash")).show(ui.ctx(), |ui| {
            ui.set_width(440.0_f32.min(ui.ctx().content_rect().width() - 40.0));
            ui.heading(&self.title);
            for line in &self.lines {
                ui.label(line);
            }
            ui.add_space(6.0);
            ui.label(&self.holds);
            ui.add_space(6.0);
            ui.weak(words::localised(
                "The space comes back when you empty the Trash.",
            ));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let cancel = ui.button("Cancel").clicked();
                let agree = ui.button(words::localised("Move to Trash")).clicked();
                (cancel || agree).then_some(agree)
            })
            .inner
        });
        let closes = modal.should_close();
        modal.inner.or(closes.then_some(false))
    }
}

fn name_them(tree: &Tree, nodes: &[NodeId]) -> String {
    match nodes {
        &[node] => format!("“{}”", tree.name(node).to_string_lossy()),
        _ => format!("{} items", size::count(nodes.len() as u64)),
    }
}

/// The path of each, up to [`MOST_NAMED`], and how many more there are.
fn name_largest(tree: &Tree, nodes: &[NodeId]) -> Vec<String> {
    let path = |&node: &NodeId| tree.path(node).display().to_string();
    if let [node] = nodes {
        return vec![path(node)];
    }
    let with_size =
        |node: &NodeId| format!("{}  ·  {}", path(node), size::format(tree.size(*node)));
    let (named, rest) = nodes.split_at(nodes.len().min(MOST_NAMED));
    let bytes: u64 = rest.iter().map(|&node| tree.size(node)).sum();
    let count = size::count(rest.len() as u64);
    let more = (!rest.is_empty()).then(|| format!("and {count} more  ·  {}", size::format(bytes)));
    named.iter().map(with_size).chain(more).collect()
}
