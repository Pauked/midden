//! Which folder is on show, what is selected, and where you have been.

use crate::tree::{NodeId, Tree};

#[derive(Debug)]
pub struct View {
    folder: NodeId,
    selected: Option<NodeId>,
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
            selected: None,
            behind: Vec::new(),
            ahead: Vec::new(),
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
            self.show(tree, node);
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
        let selected = self.selected.and_then(|node| {
            let path = old.path(node);
            let inside = new.folder_at(path.parent()?)?;
            let mut inside = new.children(inside).iter().copied();
            inside.find(|&node| Some(new.name(node)) == path.file_name())
        });
        Self {
            folder,
            selected,
            behind: self.behind.iter().filter_map(find).collect(),
            ahead: self.ahead.iter().filter_map(find).collect(),
        }
    }

    /// Selects what was just left, if it is in the new folder, so you can carry
    /// on from there.
    fn move_to(&mut self, tree: &Tree, folder: NodeId) {
        self.selected = tree.item_holding(folder, self.folder);
        self.folder = folder;
    }
}

fn can_open(tree: &Tree, node: NodeId) -> bool {
    tree.is_folder(node) && tree.size(node) > 0
}
