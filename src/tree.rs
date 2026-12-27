//! The folders and files found on a disk, with sizes added up and sorted.

use std::ffi::{OsStr, OsString};

/// A file or folder in a [`Tree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(usize);

/// A folder in a [`TreeBuilder`]. Separate from [`NodeId`] so that nothing can
/// be added inside a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderId(NodeId);

impl FolderId {
    #[must_use]
    pub fn node(self) -> NodeId {
        self.0
    }
}

#[derive(Debug)]
struct Node {
    name: OsString,
    size: u64,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    is_folder: bool,
}

/// Collects files and folders in any order; [`TreeBuilder::finish`] makes the
/// [`Tree`].
#[derive(Debug)]
pub struct TreeBuilder {
    nodes: Vec<Node>,
}

impl TreeBuilder {
    #[must_use]
    pub fn new(root_name: impl Into<OsString>) -> Self {
        Self {
            nodes: vec![Node {
                name: root_name.into(),
                size: 0,
                parent: None,
                children: Vec::new(),
                is_folder: true,
            }],
        }
    }

    #[must_use]
    pub fn root(&self) -> FolderId {
        FolderId(NodeId(0))
    }

    pub fn add_file(&mut self, parent: FolderId, name: impl Into<OsString>, size: u64) -> NodeId {
        self.add(parent, name.into(), size, false)
    }

    pub fn add_folder(&mut self, parent: FolderId, name: impl Into<OsString>) -> FolderId {
        FolderId(self.add(parent, name.into(), 0, true))
    }

    fn add(&mut self, parent: FolderId, name: OsString, size: u64, is_folder: bool) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            name,
            size,
            parent: Some(parent.0),
            children: Vec::new(),
            is_folder,
        });
        self.nodes[parent.0.0].children.push(id);
        id
    }

    /// Adds up folder sizes and sorts every folder, largest first. Equal sizes
    /// go by name, so the picture never depends on the order files were found.
    #[must_use]
    pub fn finish(mut self) -> Tree {
        // A child always comes after its parent, so going backwards means a
        // folder's own total is complete before it is added to its parent.
        for index in (1..self.nodes.len()).rev() {
            let size = self.nodes[index].size;
            if let Some(parent) = self.nodes[index].parent {
                self.nodes[parent.0].size += size;
            }
        }
        for index in 0..self.nodes.len() {
            let mut children = std::mem::take(&mut self.nodes[index].children);
            children.sort_unstable_by(|a, b| {
                let (a, b) = (&self.nodes[a.0], &self.nodes[b.0]);
                b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name))
            });
            self.nodes[index].children = children;
        }
        Tree { nodes: self.nodes }
    }
}

/// A finished scan. Children are always sorted largest first, which the layout
/// relies on.
#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    #[must_use]
    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    #[must_use]
    pub fn name(&self, id: NodeId) -> &OsStr {
        &self.nodes[id.0].name
    }

    /// Bytes on disk; for a folder, everything inside it.
    #[must_use]
    pub fn size(&self, id: NodeId) -> u64 {
        self.nodes[id.0].size
    }

    #[must_use]
    pub fn is_folder(&self, id: NodeId) -> bool {
        self.nodes[id.0].is_folder
    }

    #[must_use]
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes[id.0].parent
    }

    /// What is directly inside a folder, largest first.
    #[must_use]
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.nodes[id.0].children
    }

    /// How many folders deep a node is; the root is 0.
    #[must_use]
    pub fn depth(&self, id: NodeId) -> usize {
        std::iter::successors(self.parent(id), |&parent| self.parent(parent)).count()
    }
}
