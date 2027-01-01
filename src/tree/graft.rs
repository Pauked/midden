//! Putting a newer scan of one folder into the tree of everything around it.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::Path;

use super::{FOLDER, FolderId, GONE, NodeId, Tree};

/// Every name found of each file with several, by its number on the disk.
pub(super) type Links = HashMap<u64, Link>;

/// A file with several names, some of which may be outside what was scanned.
#[derive(Debug, Clone)]
pub(super) struct Link {
    /// How many names it has on the disk.
    links: u64,
    /// Those found, by the folder each is in.
    names: Vec<(NodeId, OsString)>,
    /// Where it is counted.
    counted: Option<NodeId>,
}

impl Tree {
    /// The same tree, made to remember the names of files with several, which
    /// [`with_folder`](Self::with_folder) needs of the newer scan.
    #[must_use]
    pub fn with_links(mut self) -> Self {
        self.links = Some(Links::new());
        self
    }

    /// Notes a name of a file with several, if the tree keeps them.
    pub fn note_name(&mut self, id: u64, links: u64, folder: FolderId, name: &OsStr) {
        if let Some(known) = &mut self.links {
            let link = known.entry(id).or_insert_with(|| Link {
                links,
                names: Vec::new(),
                counted: None,
            });
            link.names.push((folder.node(), name.to_owned()));
        }
    }

    /// Notes which of its names a file is counted under.
    pub fn note_counted(&mut self, id: u64, file: NodeId) {
        if let Some(link) = self.links.as_mut().and_then(|known| known.get_mut(&id)) {
            link.counted = Some(file);
        }
    }

    /// A copy of this tree in which `folder` holds what `newer`, a scan of only
    /// that folder, found in it. Anything else keeps its [`NodeId`]. `None` if
    /// there is no room.
    #[must_use]
    pub fn with_folder(&self, folder: FolderId, newer: &Self) -> Option<Self> {
        if self.nodes.len() + newer.nodes.len() > self.most {
            return None;
        }
        let elsewhere = self.counted_elsewhere(folder.node(), newer);
        let mut tree = self.clone();
        tree.empty(folder.node());
        let first_new = tree.contents.len();
        let mut waiting = vec![(newer.root(), folder)];
        while let Some((from, to)) = waiting.pop() {
            for &node in newer.children(from) {
                if elsewhere.contains(&node) {
                    continue;
                }
                let copy = if newer.is_folder(node) {
                    let copy = tree.add_folder(to, newer.name(node));
                    waiting.push((node, copy));
                    copy.node()
                } else {
                    tree.add_file(to, newer.name(node), newer.size(node))
                };
                tree.nodes[copy.index()].flags = newer.nodes[node.index()].flags;
                // A folder gets its date from what is in it.
                if !newer.is_folder(node) {
                    tree.set_modified(copy, newer.nodes[node.index()].modified);
                }
            }
        }
        // What was left out may have put them in another order.
        (first_new..tree.contents.len()).for_each(|contents| tree.sort_contents(contents));
        tree.settle(folder.node());
        Some(tree)
    }

    /// Takes everything out of a folder. The dates and the order of the folders
    /// above are left to [`settle`](Self::settle).
    fn empty(&mut self, folder: NodeId) {
        let (size, files) = {
            let node = &self.nodes[folder.index()];
            (node.size, node.files)
        };
        let contents = self.nodes[folder.index()].contents as usize;
        let mut going = std::mem::take(&mut self.contents[contents]);
        while let Some(gone) = going.pop() {
            let node = &mut self.nodes[gone.index()];
            node.flags |= GONE;
            if node.is(FOLDER) {
                going.append(&mut self.contents[node.contents as usize]);
            }
        }
        let mut next = Some(folder);
        while let Some(id) = next {
            let node = &mut self.nodes[id.index()];
            node.size -= size;
            node.files -= files;
            next = self.parent(id);
        }
    }

    /// The files in `newer` that are counted under another name, outside
    /// `folder`.
    ///
    /// A scan of one folder can't see those names, but the tree around it can
    /// say. A file it has in the folder was counted there, and still is. One it
    /// doesn't have there is counted elsewhere if the tree has one just like it,
    /// of the same size and date.
    fn counted_elsewhere(&self, folder: NodeId, newer: &Self) -> HashSet<NodeId> {
        let links = newer.links.iter().flat_map(HashMap::values);
        let partly: Vec<&Link> = links
            .filter(|link| (link.names.len() as u64) < link.links)
            .collect();
        // What was in each folder, looked up once as it can hold thousands.
        let mut was_in: HashMap<NodeId, HashSet<&OsStr>> = HashMap::new();
        for &(folder, _) in partly.iter().flat_map(|link| &link.names) {
            was_in.entry(folder).or_insert_with(|| {
                let before = self.folder_at(&newer.path(folder));
                let before = before.map_or(&[][..], |before| self.children(before));
                let files = before.iter().filter(|&&node| !self.is_folder(node));
                files.map(|&node| self.name(node)).collect()
            });
        }
        let was_here = |link: &Link| {
            let mut names = link.names.iter();
            names.any(|(folder, name)| {
                was_in
                    .get(folder)
                    .is_some_and(|names| names.contains(name.as_os_str()))
            })
        };
        let look = |tree: &Self, node: NodeId| (tree.size(node), tree.modified(node));
        let unsure: Vec<NodeId> = partly
            .into_iter()
            .filter(|link| !was_here(link))
            .filter_map(|link| link.counted)
            .collect();
        if unsure.is_empty() {
            return HashSet::new();
        }
        let wanted: HashSet<_> = unsure.iter().map(|&node| look(newer, node)).collect();
        let outside: HashSet<_> = self
            .nodes()
            .filter(|&node| !self.is_folder(node) && wanted.contains(&look(self, node)))
            .filter(|&node| self.item_holding(folder, node).is_none())
            .map(|node| look(self, node))
            .collect();
        let is_outside = |node: &NodeId| outside.contains(&look(newer, *node));
        unsure.into_iter().filter(is_outside).collect()
    }

    /// Whether any folder in it is where macOS keeps what is in the Trash.
    #[must_use]
    pub fn has_trash(&self) -> bool {
        let mut folders = self.folders();
        folders.any(|folder| {
            let name = Path::new(self.name(folder));
            name == Path::new(".Trash") || name == Path::new(".Trashes")
        })
    }
}
