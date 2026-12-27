//! Which folder is on show and what is selected.

use std::path::PathBuf;

use crate::tree::{NodeId, Tree};

#[derive(Debug)]
pub struct View {
    tree: Tree,
    folder: NodeId,
    selected: Option<NodeId>,
}

impl View {
    #[must_use]
    pub fn new(tree: Tree) -> Self {
        let folder = tree.root();
        Self {
            tree,
            folder,
            selected: None,
        }
    }

    #[must_use]
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    #[must_use]
    pub fn folder(&self) -> NodeId {
        self.folder
    }

    #[must_use]
    pub fn selected(&self) -> Option<NodeId> {
        self.selected
    }

    pub fn select(&mut self, node: Option<NodeId>) {
        self.selected = node;
    }

    #[must_use]
    pub fn can_zoom_in(&self) -> bool {
        self.selected.is_some_and(|node| self.can_open(node))
    }

    #[must_use]
    pub fn can_zoom_out(&self) -> bool {
        self.folder != self.tree.root()
    }

    /// Shows the selected folder on its own.
    pub fn zoom_in(&mut self) {
        if let Some(node) = self.selected.filter(|&node| self.can_open(node)) {
            self.show(node);
        }
    }

    pub fn zoom_out(&mut self) {
        if let Some(parent) = self.tree.parent(self.folder) {
            self.show(parent);
        }
    }

    pub fn zoom_full(&mut self) {
        self.show(self.tree.root());
    }

    /// Where a file or folder is on the disk. The root is named by its full path.
    #[must_use]
    pub fn path(&self, node: NodeId) -> PathBuf {
        let mut nodes: Vec<NodeId> =
            std::iter::successors(Some(node), |&node| self.tree.parent(node)).collect();
        nodes.reverse();
        nodes.iter().map(|&node| self.tree.name(node)).collect()
    }

    fn can_open(&self, node: NodeId) -> bool {
        self.tree.is_folder(node) && self.tree.size(node) > 0
    }

    fn show(&mut self, folder: NodeId) {
        self.folder = folder;
        self.selected = None;
    }
}
