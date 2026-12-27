//! What is selected: one item, or several.

use std::collections::HashSet;

use crate::tree::{NodeId, Tree};

#[derive(Debug, Default)]
pub struct Selection {
    /// The one picked last, which is what can be opened or looked at. There is
    /// always one if anything is selected.
    last: Option<NodeId>,
    /// All of them, with that one.
    all: HashSet<NodeId>,
    /// Where a run of items starts.
    start: Option<NodeId>,
}

impl Selection {
    #[must_use]
    pub fn last(&self) -> Option<NodeId> {
        self.last
    }

    #[must_use]
    pub fn start(&self) -> Option<NodeId> {
        self.start
    }

    #[must_use]
    pub fn contains(&self, node: NodeId) -> bool {
        self.all.contains(&node)
    }

    #[must_use]
    pub fn is_several(&self) -> bool {
        self.all.len() > 1
    }

    /// In no order.
    pub fn iter(&self) -> impl Iterator<Item = NodeId> {
        self.all.iter().copied()
    }

    /// Selects one item in place of any others, or nothing.
    pub fn only(&mut self, node: Option<NodeId>) {
        self.last = node;
        self.all = node.into_iter().collect();
        self.start = node;
    }

    /// Adds an item, or takes it away with anything selected inside it: a list
    /// marks a folder that holds something selected, and clicking that to be rid
    /// of it must not select the whole folder instead.
    pub fn toggle(&mut self, tree: &Tree, node: NodeId) {
        let count = self.all.len();
        self.all.retain(|&other| !is_within(tree, other, node));
        if self.all.len() == count {
            self.all.insert(node);
            self.last = Some(node);
        } else {
            self.find_last();
        }
        self.start = Some(node);
    }

    /// Selects a run of items, which ends with the one picked last.
    pub fn run(&mut self, start: NodeId, items: &[NodeId], last: NodeId) {
        self.all = items.iter().copied().chain([last]).collect();
        self.last = Some(last);
        self.start = Some(start);
    }

    /// Whether `node` is one of several, or in one of them. If so that one is
    /// now the last picked, and they all stay selected.
    pub fn keeps(&mut self, tree: &Tree, node: NodeId) -> bool {
        let mut above = std::iter::successors(Some(node), |&node| tree.parent(node));
        let found = above.find(|&node| self.contains(node));
        if !self.is_several() || found.is_none() {
            return false;
        }
        self.last = found;
        true
    }

    /// What is selected, largest first. Nothing that is inside something else
    /// selected, as it goes where that goes.
    #[must_use]
    pub fn outermost(&self, tree: &Tree) -> Vec<NodeId> {
        let is_inside = |node: NodeId| {
            let mut above = std::iter::successors(tree.parent(node), |&node| tree.parent(node));
            above.any(|node| self.contains(node))
        };
        let mut nodes: Vec<NodeId> = self.iter().filter(|&node| !is_inside(node)).collect();
        nodes.sort_by(|&a, &b| tree.largest_first(a, b).then(a.cmp(&b)));
        nodes
    }

    /// The same items in another tree, leaving out any that aren't in it.
    #[must_use]
    pub fn moved(&self, find: impl Fn(NodeId) -> Option<NodeId>) -> Self {
        let mut moved = Self {
            last: self.last.and_then(&find),
            all: self.iter().filter_map(&find).collect(),
            start: self.start.and_then(&find),
        };
        moved.find_last();
        moved
    }

    /// Makes sure that the last picked is one of them.
    fn find_last(&mut self) {
        self.last = self.last.filter(|node| self.all.contains(node));
        self.last = self.last.or_else(|| self.all.iter().min().copied());
    }
}

/// Whether `node` is `folder`, or is in it.
fn is_within(tree: &Tree, node: NodeId, folder: NodeId) -> bool {
    std::iter::successors(Some(node), |&node| tree.parent(node)).any(|node| node == folder)
}

#[cfg(test)]
mod tests {
    use super::Selection;
    use crate::tree::{NodeId, Tree};

    /// `films`, `films/reel` and `note`.
    fn tree() -> Option<(Tree, [NodeId; 3])> {
        let mut tree = Tree::new("/disk");
        let films = tree.add_folder(tree.top(), "films");
        tree.add_file(films, "reel", 5);
        tree.add_file(tree.top(), "note", 2);
        let find = |path: &str| tree.node_at(path.as_ref());
        let nodes = [
            find("/disk/films")?,
            find("/disk/films/reel")?,
            find("/disk/note")?,
        ];
        Some((tree, nodes))
    }

    #[test]
    fn a_folder_and_something_in_it_count_once() -> Result<(), &'static str> {
        let (tree, [films, reel, note]) = tree().ok_or("no tree")?;
        let mut selection = Selection::default();
        selection.run(reel, &[reel, note, films], films);
        assert_eq!(selection.outermost(&tree), [films, note]);
        Ok(())
    }

    #[test]
    fn taking_away_a_folder_that_holds_something_selected_never_selects_it()
    -> Result<(), &'static str> {
        let (tree, [films, reel, note]) = tree().ok_or("no tree")?;
        let mut selection = Selection::default();
        selection.only(Some(reel));
        selection.toggle(&tree, note);
        selection.toggle(&tree, films);
        assert_eq!(selection.outermost(&tree), [note]);
        assert_eq!(selection.last(), Some(note));
        selection.toggle(&tree, note);
        assert_eq!(selection.last(), None);
        Ok(())
    }
}
