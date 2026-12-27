//! The folders and files found on a disk, with sizes added up and sorted.

use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as Atomic};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A file or folder in a [`Tree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(usize);

impl NodeId {
    /// Its place in [`Tree::nodes`].
    #[must_use]
    pub fn index(self) -> usize {
        self.0
    }
}

/// A folder in a [`Tree`]. Separate from [`NodeId`] so that nothing can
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

/// Everything found so far. Files and folders can be added in any order, and
/// folder sizes are always up to date.
#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Node>,
    files: u64,
}

impl Tree {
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
            files: 0,
        }
    }

    /// The root, for adding things to.
    #[must_use]
    pub fn top(&self) -> FolderId {
        FolderId(self.root())
    }

    /// Adds a file, and its size to every folder it is in.
    pub fn add_file(&mut self, parent: FolderId, name: impl Into<OsString>, size: u64) -> NodeId {
        let id = self.add(parent, name.into(), size, false);
        self.files += 1;
        let mut above = Some(parent.0);
        while let Some(folder) = above {
            let folder = &mut self.nodes[folder.0];
            folder.size += size;
            above = folder.parent;
        }
        id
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

    /// Puts what is in every folder in order, for when nothing more will be added.
    pub fn sort(&mut self) {
        for index in 0..self.nodes.len() {
            let mut children = std::mem::take(&mut self.nodes[index].children);
            children.sort_by(|&a, &b| self.largest_first(a, b));
            self.nodes[index].children = children;
        }
    }

    /// Equal sizes go by name, so the picture never depends on the order files
    /// were found.
    #[must_use]
    pub fn largest_first(&self, a: NodeId, b: NodeId) -> Ordering {
        let (a, b) = (&self.nodes[a.0], &self.nodes[b.0]);
        b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name))
    }

    #[must_use]
    pub fn files(&self) -> u64 {
        self.files
    }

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

    /// The node as a folder to add things to, if it is one.
    #[must_use]
    pub fn folder(&self, id: NodeId) -> Option<FolderId> {
        self.is_folder(id).then_some(FolderId(id))
    }

    /// What is directly inside a folder: largest first once the tree is
    /// sorted, and until then in the order it was found.
    #[must_use]
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.nodes[id.0].children
    }

    /// Where a node is on the disk. The root is named by its full path.
    #[must_use]
    pub fn path(&self, id: NodeId) -> PathBuf {
        let mut nodes: Vec<NodeId> =
            std::iter::successors(Some(id), |&node| self.parent(node)).collect();
        nodes.reverse();
        nodes.iter().map(|&node| self.name(node)).collect()
    }

    /// The folder at a path on the disk, if it has been found.
    #[must_use]
    pub fn folder_at(&self, path: &Path) -> Option<NodeId> {
        let below = path.strip_prefix(self.name(self.root())).ok()?;
        below.iter().try_fold(self.root(), |folder, name| {
            let mut inside = self.children(folder).iter().copied();
            inside.find(|&node| self.is_folder(node) && self.name(node) == name)
        })
    }

    /// Everything, in the order it was found: a folder before what is in it.
    pub fn nodes(&self) -> impl Iterator<Item = NodeId> {
        (0..self.nodes.len()).map(NodeId)
    }

    /// Every folder below the root.
    pub fn folders(&self) -> impl Iterator<Item = NodeId> {
        (1..self.nodes.len())
            .map(NodeId)
            .filter(|&id| self.is_folder(id))
    }

    /// The item directly inside `folder` that is `id`, or that holds it.
    #[must_use]
    pub fn item_holding(&self, folder: NodeId, id: NodeId) -> Option<NodeId> {
        std::iter::successors(Some(id), |&node| self.parent(node))
            .find(|&node| self.parent(node) == Some(folder))
    }

    /// How many folders deep a node is; the root is 0.
    #[must_use]
    pub fn depth(&self, id: NodeId) -> usize {
        std::iter::successors(self.parent(id), |&parent| self.parent(parent)).count()
    }
}

/// A tree that one thread adds to while another shows it.
#[derive(Debug)]
pub struct SharedTree {
    tree: Mutex<Tree>,
    is_stopped: AtomicBool,
}

impl SharedTree {
    #[must_use]
    pub fn new(tree: Tree) -> Self {
        Self {
            tree: Mutex::new(tree),
            is_stopped: AtomicBool::new(false),
        }
    }

    /// Hold this only briefly: the other thread is kept waiting.
    pub fn lock(&self) -> MutexGuard<'_, Tree> {
        self.tree.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells the thread that is adding to it that nobody is watching any more.
    pub fn stop(&self) {
        self.is_stopped.store(true, Atomic::Relaxed);
    }

    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.is_stopped.load(Atomic::Relaxed)
    }
}
