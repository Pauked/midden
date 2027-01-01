//! The folders and files found on a disk, with sizes added up and sorted.

mod details;
mod graft;

use std::cmp::Ordering;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as Atomic};
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// A file or folder in a [`Tree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u32);

impl NodeId {
    /// Its place in [`Tree::nodes`].
    #[must_use]
    pub fn index(self) -> usize {
        self.0 as usize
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

const FOLDER: u8 = 1;
/// It has been removed. Its place is kept, so that every other id still fits.
const GONE: u8 = 2;

/// Kept small: a scan of a whole drive has millions.
#[derive(Debug, Clone)]
struct Node {
    size: u64,
    /// When it was last changed, in seconds since 1970; for a folder, the newest
    /// file in it. 0 if not known.
    modified: u64,
    /// Where its name starts in [`Tree::names`]. It ends where the next one's
    /// starts, as they are added together.
    name: usize,
    /// The folder it is in. The root's is itself.
    parent: u32,
    /// How many files it is: one, or as many as are inside.
    files: u32,
    /// For a folder, its place in [`Tree::contents`].
    contents: u32,
    flags: u8,
}

impl Node {
    fn is(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

/// Everything found so far. Files and folders can be added in any order, and
/// folder sizes are always up to date.
#[derive(Debug, Clone)]
pub struct Tree {
    nodes: Vec<Node>,
    /// Every name, one after another, in the order of `nodes`.
    names: Vec<u8>,
    /// What is directly inside each folder.
    contents: Vec<Vec<NodeId>>,
    /// How long each file is, in the order of `nodes`, if that is wanted.
    lengths: Option<Vec<u64>>,
    /// The names of files with several, if they are wanted.
    links: Option<graft::Links>,
    /// The most items it holds, the root among them.
    most: usize,
}

/// The most items a tree can hold, so every id fits in a `u32` and no count of
/// files can overflow. It would take hundreds of gigabytes to get there.
const MOST: usize = u32::MAX as usize;

/// A place in one of the tree's lists. Below [`MOST`] while the tree has room.
fn place(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

impl Tree {
    #[must_use]
    pub fn new(root_name: impl AsRef<OsStr>) -> Self {
        Self::with_limit(root_name, MOST)
    }

    /// A tree that holds at most `most` items, the root among them, or as many
    /// as any tree can if that is fewer.
    #[must_use]
    pub fn with_limit(root_name: impl AsRef<OsStr>, most: usize) -> Self {
        Self {
            nodes: vec![Node {
                size: 0,
                modified: 0,
                name: 0,
                parent: 0,
                files: 0,
                contents: 0,
                flags: FOLDER,
            }],
            names: root_name.as_ref().as_bytes().to_vec(),
            contents: vec![Vec::new()],
            lengths: None,
            links: None,
            most: most.clamp(1, MOST),
        }
    }

    /// Whether another item can be added. Once it can't, anything more is left
    /// out, so ask before adding what comes from a disk.
    #[must_use]
    pub fn has_room(&self) -> bool {
        self.nodes.len() < self.most
    }

    /// The root, for adding things to.
    #[must_use]
    pub fn top(&self) -> FolderId {
        FolderId(self.root())
    }

    /// Adds a file, and its size to every folder it is in.
    pub fn add_file(&mut self, parent: FolderId, name: impl AsRef<OsStr>, size: u64) -> NodeId {
        let id = self.add(parent, name.as_ref(), size, false);
        let mut above = Some(parent.0);
        while let Some(folder) = above {
            let node = &mut self.nodes[folder.index()];
            node.size += size;
            node.files += 1;
            above = self.parent(folder);
        }
        id
    }

    pub fn add_folder(&mut self, parent: FolderId, name: impl AsRef<OsStr>) -> FolderId {
        FolderId(self.add(parent, name.as_ref(), 0, true))
    }

    fn add(&mut self, parent: FolderId, name: &OsStr, size: u64, is_folder: bool) -> NodeId {
        debug_assert!(self.has_room(), "added to a full tree");
        let id = NodeId(place(self.nodes.len()));
        let contents = if is_folder {
            self.contents.push(Vec::new());
            place(self.contents.len() - 1)
        } else {
            0
        };
        self.nodes.push(Node {
            size,
            modified: 0,
            name: self.names.len(),
            parent: parent.0.0,
            files: u32::from(!is_folder),
            contents,
            flags: if is_folder { FOLDER } else { 0 },
        });
        self.names.extend_from_slice(name.as_bytes());
        let inside = self.nodes[parent.0.index()].contents;
        self.contents[inside as usize].push(id);
        id
    }

    /// Says when a file was last changed, in seconds since 1970.
    pub fn set_modified(&mut self, file: NodeId, seconds: u64) {
        let mut next = Some(file);
        while let Some(id) = next {
            let node = &mut self.nodes[id.index()];
            if node.modified >= seconds {
                return;
            }
            node.modified = seconds;
            next = self.parent(id);
        }
    }

    /// Adds a file just like one in another tree.
    pub fn copy_file(&mut self, parent: FolderId, from: &Self, file: NodeId) {
        let copy = self.add_file(parent, from.name(file), from.size(file));
        self.set_modified(copy, from.nodes[file.index()].modified);
    }

    /// Takes away a file, or a folder and everything in it. The root stays.
    pub fn remove(&mut self, id: NodeId) {
        let Some(parent) = self.parent(id).filter(|_| !self.is_gone(id)) else {
            return;
        };
        let (size, files) = (self.size(id), self.nodes[id.index()].files);
        let mut going = vec![id];
        while let Some(gone) = going.pop() {
            let node = &mut self.nodes[gone.index()];
            node.flags |= GONE;
            if node.is(FOLDER) {
                going.append(&mut self.contents[node.contents as usize]);
            }
        }
        let inside = self.nodes[parent.index()].contents as usize;
        self.contents[inside].retain(|&child| child != id);
        let mut above = Some(parent);
        while let Some(folder) = above {
            let node = &mut self.nodes[folder.index()];
            node.size -= size;
            node.files -= files;
            above = self.parent(folder);
        }
        self.settle(parent);
    }

    /// Puts right the dates and the order of a folder and those it is in, once
    /// something has gone from it.
    fn settle(&mut self, folder: NodeId) {
        let mut next = Some(folder);
        while let Some(folder) = next {
            let children = self.children(folder).iter();
            let newest = children.map(|child| self.nodes[child.index()].modified);
            self.nodes[folder.index()].modified = newest.max().unwrap_or(0);
            self.sort_contents(self.nodes[folder.index()].contents as usize);
            next = self.parent(folder);
        }
    }

    #[must_use]
    pub fn is_gone(&self, id: NodeId) -> bool {
        self.nodes[id.index()].is(GONE)
    }

    /// Puts what is in every folder in order, for when nothing more will be added.
    pub fn sort(&mut self) {
        for folder in 0..self.contents.len() {
            self.sort_contents(folder);
        }
    }

    fn sort_contents(&mut self, folder: usize) {
        let mut children = std::mem::take(&mut self.contents[folder]);
        children.sort_by(|&a, &b| self.largest_first(a, b));
        self.contents[folder] = children;
    }

    /// Equal sizes go by name, so the picture never depends on the order files
    /// were found.
    #[must_use]
    pub fn largest_first(&self, a: NodeId, b: NodeId) -> Ordering {
        let (size_a, size_b) = (self.size(a), self.size(b));
        size_b
            .cmp(&size_a)
            .then_with(|| self.name(a).cmp(self.name(b)))
    }

    #[must_use]
    pub fn files(&self) -> u64 {
        self.files_in(self.root())
    }

    /// How many files are in a folder, at any depth. A file counts as one.
    #[must_use]
    pub fn files_in(&self, id: NodeId) -> u64 {
        self.nodes[id.index()].files.into()
    }

    /// When a file was last changed, or the newest file in a folder, in seconds
    /// since 1970. `None` if it isn't known.
    #[must_use]
    pub fn modified(&self, id: NodeId) -> Option<u64> {
        Some(self.nodes[id.index()].modified).filter(|&seconds| seconds > 0)
    }

    #[must_use]
    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    #[must_use]
    pub fn name(&self, id: NodeId) -> &OsStr {
        let start = self.nodes[id.index()].name;
        let next = self.nodes.get(id.index() + 1);
        let end = next.map_or(self.names.len(), |next| next.name);
        OsStr::from_bytes(&self.names[start..end])
    }

    /// Bytes on disk; for a folder, everything inside it.
    #[must_use]
    pub fn size(&self, id: NodeId) -> u64 {
        self.nodes[id.index()].size
    }

    #[must_use]
    pub fn is_folder(&self, id: NodeId) -> bool {
        self.nodes[id.index()].is(FOLDER)
    }

    #[must_use]
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        (id != self.root()).then(|| NodeId(self.nodes[id.index()].parent))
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
        let node = &self.nodes[id.index()];
        match node.is(FOLDER) {
            true => &self.contents[node.contents as usize],
            false => &[],
        }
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

    /// The file or folder at a path on the disk, if it has been found.
    #[must_use]
    pub fn node_at(&self, path: &Path) -> Option<NodeId> {
        if path == Path::new(self.name(self.root())) {
            return Some(self.root());
        }
        let folder = self.folder_at(path.parent()?)?;
        let mut inside = self.children(folder).iter().copied();
        inside.find(|&node| Some(self.name(node)) == path.file_name())
    }

    /// How many there have been, with any that have gone. Every
    /// [`NodeId::index`] is below this.
    #[must_use]
    pub fn places(&self) -> usize {
        self.nodes.len()
    }

    /// The node in one of its [`places`](Self::places).
    #[must_use]
    pub fn at(&self, index: usize) -> NodeId {
        debug_assert!(index < self.nodes.len());
        NodeId(place(index))
    }

    /// Everything, in the order it was found: a folder before what is in it.
    pub fn nodes(&self) -> impl Iterator<Item = NodeId> {
        let all = (0..self.nodes.len()).map(|index| NodeId(place(index)));
        all.filter(|&id| !self.is_gone(id))
    }

    /// Every folder below the root.
    pub fn folders(&self) -> impl Iterator<Item = NodeId> {
        let below_root = self.nodes().skip(1);
        below_root.filter(|&id| self.is_folder(id))
    }

    /// The item directly inside `folder` that is `id`, or that holds it.
    #[must_use]
    pub fn item_holding(&self, folder: NodeId, id: NodeId) -> Option<NodeId> {
        std::iter::successors(Some(id), |&node| self.parent(node))
            .find(|&node| self.parent(node) == Some(folder))
    }

    /// Their paths, one to a line.
    #[must_use]
    pub fn paths_as_text(&self, nodes: &[NodeId]) -> String {
        let paths: Vec<String> = nodes
            .iter()
            .map(|&node| self.path(node).display().to_string())
            .collect();
        paths.join("\n")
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
    tree: RwLock<Tree>,
    is_stopped: AtomicBool,
}

impl SharedTree {
    #[must_use]
    pub fn new(tree: Tree) -> Self {
        Self {
            tree: RwLock::new(tree),
            is_stopped: AtomicBool::new(false),
        }
    }

    /// To change it. Hold this only briefly: everything else is kept waiting.
    pub fn lock(&self) -> RwLockWriteGuard<'_, Tree> {
        self.tree.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// To look at it, which several threads can do at once. A scan is kept
    /// waiting, so hold this only briefly during one.
    pub fn read(&self) -> RwLockReadGuard<'_, Tree> {
        self.tree.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// The tree itself, once nothing else has it.
    #[must_use]
    pub fn into_inner(self) -> Tree {
        self.tree
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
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

#[cfg(test)]
mod tests {
    use super::Node;

    #[test]
    fn a_node_stays_small() {
        // A scan of a whole drive holds millions of them.
        assert_eq!(size_of::<Node>(), 40);
    }
}
