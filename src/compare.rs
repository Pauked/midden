//! What is in only one of two folders, or another size, such as a drive that has failed
//! and the backup of it.
//!
//! Not the same as [`changes`](crate::changes), which is of one folder at two
//! times: here the names and sizes come from two disks, which may write the
//! same thing differently.

mod names;
pub mod report;

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use crate::tree::{NodeId, Tree};

/// What files take up space in, on nearly every disk.
const BLOCK: u64 = 4096;

/// A folder to compare, somewhere in a scan.
#[derive(Clone, Copy)]
pub struct Side<'a> {
    pub tree: &'a Tree,
    pub folder: NodeId,
    /// The paths that scan could not read.
    pub unreadable: &'a [PathBuf],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Only in one of them.
    Missing,
    /// It is there, but not as long.
    Different,
    /// It takes up another amount of space, and an old scan doesn't say how
    /// long it was.
    MayDiffer,
    /// One of the scans could not look.
    Unknown,
}

/// A file, or a folder with everything in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difference {
    pub what: What,
    /// In the tree before, or for something extra, in the one after.
    pub node: NodeId,
    /// In the tree after, if it is there.
    pub other: Option<NodeId>,
    pub total: Total,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Total {
    pub files: u64,
    /// As it was before: how long the files were, or the space they took up if
    /// that is all that is known.
    pub bytes: u64,
}

#[derive(Debug, Default)]
pub struct Comparison {
    /// In the order of their paths.
    pub differences: Vec<Difference>,
    /// What the scan before could not read, and has no place for.
    pub unnamed: Vec<PathBuf>,
    /// Files that are in both.
    pub same: u64,
    /// What is only in the one after, by its place in that tree, in the order of
    /// their paths. What the scan before could not have seen is left out.
    pub extra: Vec<Difference>,
}

impl Comparison {
    #[must_use]
    pub fn between(before: Side<'_>, after: Side<'_>) -> Self {
        let (shut_before, shut_after) = (Shut::of(before), Shut::of(after));
        let mut comparison = Self {
            unnamed: shut_before.paths.clone(),
            ..Self::default()
        };
        let mut waiting = vec![(before.folder, after.folder)];
        while let Some((was, is)) = waiting.pop() {
            if shut_before.folders.contains(&was) {
                comparison.add(before.tree, What::Unknown, was, Some(is));
            }
            let pairs = names::pair((before.tree, was), (after.tree, is));
            for (was, is) in pairs.both {
                if before.tree.is_folder(was) {
                    waiting.push((was, is));
                } else {
                    match size_differs(before.tree, was, after.tree, is) {
                        Some(what) => comparison.add(before.tree, what, was, Some(is)),
                        None => comparison.same += 1,
                    }
                }
            }
            for node in pairs.only_before {
                let is_shut =
                    shut_after.folders.contains(&is) || shut_after.has(is, before.tree.name(node));
                let what = if is_shut {
                    What::Unknown
                } else {
                    What::Missing
                };
                comparison.add(before.tree, what, node, None);
            }
            if shut_before.folders.contains(&was) {
                continue;
            }
            for node in pairs.only_after {
                if !shut_before.has(was, after.tree.name(node)) {
                    comparison.extra.push(Difference {
                        what: What::Missing,
                        node,
                        other: None,
                        total: total(after.tree, node),
                    });
                }
            }
        }
        let differences = &mut comparison.differences;
        differences.sort_by_cached_key(|found| before.tree.path(found.node));
        let extra = &mut comparison.extra;
        extra.sort_by_cached_key(|found| after.tree.path(found.node));
        comparison
    }

    fn add(&mut self, tree: &Tree, what: What, node: NodeId, other: Option<NodeId>) {
        // A folder that is in both is there to say that it wasn't read. What is
        // known to be in it has been compared.
        let total = match other {
            Some(_) if tree.is_folder(node) => Total::default(),
            _ => total(tree, node),
        };
        self.differences.push(Difference {
            what,
            node,
            other,
            total,
        });
    }

    #[must_use]
    pub fn total(&self, what: What) -> Total {
        sum(self.differences.iter().filter(|found| found.what == what))
    }

    /// Whether everything there was before is certainly there after.
    #[must_use]
    pub fn is_all_there(&self) -> bool {
        self.differences.is_empty() && self.unnamed.is_empty()
    }
}

/// What some differences come to.
pub fn sum<'a>(found: impl Iterator<Item = &'a Difference>) -> Total {
    found.fold(Total::default(), |sum, found| Total {
        files: sum.files + found.total.files,
        bytes: sum.bytes + found.total.bytes,
    })
}

/// The folder at `path` below `top`, by the same rules for names.
#[must_use]
pub fn folder_below(tree: &Tree, top: NodeId, path: &Path) -> Option<NodeId> {
    path.components().try_fold(top, |folder, part| {
        let name = match part {
            Component::Normal(name) => name,
            Component::CurDir => return Some(folder),
            _ => return None,
        };
        let inside = || {
            let children = tree.children(folder).iter().copied();
            children.filter(|&node| tree.is_folder(node))
        };
        let exact = inside().find(|&node| tree.name(node) == name);
        exact.or_else(|| {
            let wanted = names::plain(name)?;
            inside().find(|&node| names::plain(tree.name(node)).as_ref() == Some(&wanted))
        })
    })
}

/// What a scan could not look at, by its place in the tree.
struct Shut {
    folders: HashSet<NodeId>,
    /// Things with no place of their own: the folder each is in, and its name.
    names: HashSet<(NodeId, String)>,
    /// The paths of those.
    paths: Vec<PathBuf>,
}

impl Shut {
    fn of(side: Side<'_>) -> Self {
        let tree = side.tree;
        let top = tree.path(side.folder);
        let mut shut = Self {
            folders: tree
                .nodes()
                .filter(|&node| tree.is_unknown_inside(node))
                .collect(),
            names: HashSet::new(),
            paths: Vec::new(),
        };
        for path in side.unreadable {
            // If the folder chosen is itself inside it, nothing of it is known.
            if top.starts_with(path) {
                shut.folders.insert(side.folder);
            }
            if !path.starts_with(&top) {
                continue;
            }
            if let Some(folder) = tree.folder_at(path) {
                shut.folders.insert(folder);
                continue;
            }
            shut.paths.push(path.clone());
            let folder = path.parent().and_then(|folder| tree.folder_at(folder));
            let name = path.file_name().and_then(names::plain);
            shut.names.extend(folder.zip(name));
        }
        shut
    }

    fn has(&self, folder: NodeId, name: &OsStr) -> bool {
        !self.names.is_empty()
            && names::plain(name).is_some_and(|name| self.names.contains(&(folder, name)))
    }
}

/// Everything in a folder, or one file.
#[must_use]
pub fn files(tree: &Tree, node: NodeId) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut waiting = vec![node];
    while let Some(node) = waiting.pop() {
        if tree.is_folder(node) {
            waiting.extend(tree.children(node));
        } else {
            found.push(node);
        }
    }
    found
}

fn total(tree: &Tree, node: NodeId) -> Total {
    let files = files(tree, node);
    Total {
        files: files.len() as u64,
        bytes: files.iter().map(|&file| bytes(tree, file)).sum(),
    }
}

/// How long a file is, or the space it takes up if that is all that is known.
#[must_use]
pub fn bytes(tree: &Tree, file: NodeId) -> u64 {
    tree.length(file).unwrap_or(tree.size(file))
}

fn size_differs(before: &Tree, was: NodeId, after: &Tree, is: NodeId) -> Option<What> {
    let (old, new) = (before.length(was), after.length(is));
    if let (Some(old), Some(new)) = (old, new) {
        return (old != new).then_some(What::Different);
    }
    // One disk can squeeze a file that another keeps in full, so it is enough
    // for either way of looking at it to fit.
    let fits = |length: Option<u64>, space: u64| {
        length.is_some_and(|length| length.next_multiple_of(BLOCK) == space)
    };
    let (space_before, space_after) = (before.size(was), after.size(is));
    let is_same = space_before == space_after || fits(old, space_after) || fits(new, space_before);
    (!is_same).then_some(What::MayDiffer)
}
