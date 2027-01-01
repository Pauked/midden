//! What may go to the Trash, and what the map does once it has.

use std::path::{Path, PathBuf};

use tracing::info;

use super::Session;
use crate::date;
use crate::problem::Problem;
use crate::size;
use crate::system;
use crate::trash::Question;
use crate::tree::NodeId;
use crate::words;

impl Session {
    /// Whether it is waiting for an answer.
    #[must_use]
    pub fn is_asking(&self) -> bool {
        self.question.is_some()
    }

    /// Asks before moving things to the Trash, or says why they can't be.
    pub fn ask_to_trash(&mut self, paths: &[PathBuf], home: &Path) {
        self.notice = None;
        self.problem = self.trash_problem(paths, home).map(|text| {
            let missing = paths
                .iter()
                .find(|path| self.disk.is_folder(path).is_none());
            let again = missing.and_then(|path| self.nearest_there(path));
            Problem { text, again }
        });
        if self.problem.is_none() {
            let tree = self.tree.read();
            let scanned = self
                .scanned_at
                .map(|time| date::format(time, self.disk.now()));
            let nodes: Vec<NodeId> = paths.iter().filter_map(|path| tree.node_at(path)).collect();
            self.question = Some(Question::new(&tree, &nodes, scanned.as_deref()));
        }
    }

    /// Why things on the map can't be moved to the Trash. One that can't be is
    /// enough to leave them all alone.
    #[must_use]
    pub fn trash_problem(&self, paths: &[PathBuf], home: &Path) -> Option<String> {
        if self.is_scanning() {
            return Some(format!(
                "nothing can be moved to the {} during a scan",
                words::trash()
            ));
        }
        let problem = paths
            .iter()
            .find_map(|path| self.problem_with(path, home))?;
        Some(match paths.len() {
            1 => problem,
            count => format!("{problem}. None of the {count} items was moved"),
        })
    }

    fn problem_with(&self, path: &Path, home: &Path) -> Option<String> {
        let shown = path.display();
        if let Some(reason) = system::refusal(path, &self.root, home) {
            return Some(format!(
                "can't move {shown} to the {}: {reason}",
                words::trash()
            ));
        }
        let tree = self.tree.read();
        let on_map = tree.node_at(path).map(|node| tree.is_folder(node));
        let on_disk = self.disk.is_folder(path);
        (on_map.is_none() || on_map != on_disk)
            .then(|| format!("{shown} has gone or changed since the scan, so was left alone"))
    }

    /// Takes things that are now in the Trash off the map.
    pub fn trashed(&mut self, paths: &[PathBuf]) {
        let mut tree = self.tree.lock();
        let nodes: Vec<NodeId> = paths.iter().filter_map(|path| tree.node_at(path)).collect();
        let name = match nodes[..] {
            [] => return,
            [node] => tree.name(node).to_string_lossy().into_owned(),
            _ => format!("{} items", nodes.len()),
        };
        let bytes: u64 = nodes.iter().map(|&node| tree.size(node)).sum();
        for node in nodes {
            info!(path = %tree.path(node).display(), bytes = tree.size(node), "moved to the Trash");
            tree.remove(node);
        }
        self.window.leave_out_gone(&tree);
        drop(tree);
        self.trashed += bytes;
        let trash = words::trash();
        self.notice = Some(format!(
            "Moved {name} to the {trash}. Empty the {trash} to get {} back",
            size::format(bytes)
        ));
        if let Some(time) = self.scanned_at {
            self.keep(time);
        }
    }
}
