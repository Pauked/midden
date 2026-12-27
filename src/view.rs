//! Which folder is on show, what is selected, and where you have been.

use crate::selection::Selection;
use crate::tree::{NodeId, Tree};

#[derive(Debug)]
pub struct View {
    folder: NodeId,
    pub selection: Selection,
    /// Folders to go back to, the last one first to be used.
    behind: Vec<NodeId>,
    /// Folders to go forward to again after going back.
    ahead: Vec<NodeId>,
}

impl View {
    #[must_use]
    pub fn new(tree: &Tree) -> Self {
        Self {
            folder: tree.root(),
            selection: Selection::default(),
            behind: Vec::new(),
            ahead: Vec::new(),
        }
    }

    #[must_use]
    pub fn folder(&self) -> NodeId {
        self.folder
    }

    /// The item picked last.
    #[must_use]
    pub fn selected(&self) -> Option<NodeId> {
        self.selection.last()
    }

    pub fn select(&mut self, node: Option<NodeId>) {
        self.selection.only(node);
    }

    #[must_use]
    pub fn can_zoom_in(&self, tree: &Tree) -> bool {
        self.selected().is_some_and(|node| can_open(tree, node))
    }

    #[must_use]
    pub fn can_zoom_out(&self, tree: &Tree) -> bool {
        self.folder != tree.root()
    }

    /// Shows the selected folder on its own.
    pub fn zoom_in(&mut self, tree: &Tree) {
        if let Some(node) = self.selected().filter(|&node| can_open(tree, node)) {
            self.show(tree, node);
        }
    }

    /// Shows a folder on its own, or a file in the folder it is in.
    pub fn open(&mut self, tree: &Tree, node: NodeId) {
        if tree.is_folder(node) {
            self.select(Some(node));
            self.zoom_in(tree);
        } else if let Some(folder) = tree.parent(node) {
            self.show(tree, folder);
            self.select(Some(node));
        }
    }

    pub fn zoom_out(&mut self, tree: &Tree) {
        if let Some(parent) = tree.parent(self.folder) {
            self.show(tree, parent);
        }
    }

    pub fn zoom_full(&mut self, tree: &Tree) {
        self.show(tree, tree.root());
    }

    pub fn show(&mut self, tree: &Tree, folder: NodeId) {
        if folder != self.folder {
            self.behind.push(self.folder);
            self.ahead.clear();
            self.move_to(tree, folder);
        }
    }

    /// Returns to the folder shown before this one. `false` if there is none.
    pub fn back(&mut self, tree: &Tree) -> bool {
        let Some(folder) = self.behind.pop() else {
            return false;
        };
        self.ahead.push(self.folder);
        self.move_to(tree, folder);
        true
    }

    pub fn forward(&mut self, tree: &Tree) {
        if let Some(folder) = self.ahead.pop() {
            self.behind.push(self.folder);
            self.move_to(tree, folder);
        }
    }

    /// The same place in a newer scan. Folders that have gone are left out, and
    /// if the one on show has, the nearest still there is shown.
    #[must_use]
    pub fn moved_to(&self, old: &Tree, new: &Tree) -> Self {
        let find = |&folder: &NodeId| new.folder_at(&old.path(folder));
        let folder = std::iter::successors(Some(self.folder), |&folder| old.parent(folder))
            .find_map(|folder| find(&folder))
            .unwrap_or(new.root());
        Self {
            folder,
            selection: self.selection.moved(|node| new.node_at(&old.path(node))),
            behind: self.behind.iter().filter_map(find).collect(),
            ahead: self.ahead.iter().filter_map(find).collect(),
        }
    }

    /// Leaves out what has been removed from the tree. If that is the folder on
    /// show, the one it was in is shown.
    pub fn leave_out_gone(&mut self, tree: &Tree) {
        let is_here = |folder: &NodeId| !tree.is_gone(*folder);
        self.folder = std::iter::successors(Some(self.folder), |&folder| tree.parent(folder))
            .find(is_here)
            .unwrap_or(tree.root());
        self.selection = self.selection.moved(|node| Some(node).filter(is_here));
        self.behind.retain(is_here);
        self.ahead.retain(is_here);
    }

    /// Selects what was just left, if it is in the new folder, so you can carry
    /// on from there.
    fn move_to(&mut self, tree: &Tree, folder: NodeId) {
        self.select(tree.item_holding(folder, self.folder));
        self.folder = folder;
    }
}

fn can_open(tree: &Tree, node: NodeId) -> bool {
    tree.is_folder(node) && tree.size(node) > 0
}
