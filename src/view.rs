//! Which folder is on show and what is selected.

use crate::tree::{NodeId, Tree};

#[derive(Debug)]
pub struct View {
    folder: NodeId,
    selected: Option<NodeId>,
}

impl View {
    #[must_use]
    pub fn new(tree: &Tree) -> Self {
        Self {
            folder: tree.root(),
            selected: None,
        }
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
    pub fn can_zoom_in(&self, tree: &Tree) -> bool {
        self.selected.is_some_and(|node| can_open(tree, node))
    }

    #[must_use]
    pub fn can_zoom_out(&self, tree: &Tree) -> bool {
        self.folder != tree.root()
    }

    /// Shows the selected folder on its own.
    pub fn zoom_in(&mut self, tree: &Tree) {
        if let Some(node) = self.selected.filter(|&node| can_open(tree, node)) {
            self.show(node);
        }
    }

    pub fn zoom_out(&mut self, tree: &Tree) {
        if let Some(parent) = tree.parent(self.folder) {
            self.show(parent);
        }
    }

    pub fn zoom_full(&mut self, tree: &Tree) {
        self.show(tree.root());
    }

    pub fn show(&mut self, folder: NodeId) {
        self.folder = folder;
        self.selected = None;
    }
}

fn can_open(tree: &Tree, node: NodeId) -> bool {
    tree.is_folder(node) && tree.size(node) > 0
}
