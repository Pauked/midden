//! What has changed between two scans of the same folder.
//!
//! Only what differs is kept, as a small tree of its own: the folders that hold
//! a change, and in them what is new, gone, or another size.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::tree::{NodeId, Tree};

/// A folder is listed as one if no single change in it is at least this part of
/// the whole, as nobody could make sense of thousands of small ones.
const WORTH_LISTING: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    New,
    Gone,
    /// It was there both times. A folder with changes in it is this.
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub name: OsString,
    pub kind: Kind,
    pub is_folder: bool,
    /// Its place among the items. The first is the folder that was scanned.
    pub parent: usize,
    /// Bytes more than before, or fewer.
    pub grown: i64,
}

impl Item {
    /// One that holds the changes, and has none of its own.
    fn is_changed_folder(&self) -> bool {
        self.is_folder && self.kind == Kind::Changed
    }
}

/// What an item's own changes come to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Inside {
    items: Range<usize>,
    /// The largest single change at any depth, either way. 0 if there is none.
    largest: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Changes {
    since: SystemTime,
    items: Vec<Item>,
    inside: Vec<Inside>,
}

/// One to list.
#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    /// From the folder that was scanned.
    pub path: PathBuf,
    pub kind: Kind,
    pub is_folder: bool,
    pub grown: i64,
}

/// What it all comes to in one folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Total {
    /// The folder itself was not there before.
    IsNew,
    Unchanged,
    /// Bytes more than before, or fewer. It can be 0, if they cancel out.
    Changed(i64),
}

impl Changes {
    /// `since` is when the old scan was made.
    #[must_use]
    pub fn between(old: &Tree, new: &Tree, since: SystemTime) -> Self {
        let mut items = vec![Item {
            name: OsString::new(),
            kind: Kind::Changed,
            is_folder: true,
            parent: 0,
            grown: 0,
        }];
        // The folder an item was, and is, for one that was there both times.
        let mut both = vec![Some((old.root(), new.root()))];
        let mut moved = Moved::default();
        let mut next = 0;
        while next < items.len() {
            if let Some((was, is)) = both[next] {
                for (kind, before, after) in differences(old, new, was, is) {
                    let Some((tree, node)) = after
                        .map(|node| (new, node))
                        .or(before.map(|node| (old, node)))
                    else {
                        continue;
                    };
                    moved.note(kind, tree, node, items.len());
                    let bytes = |tree: &Tree, node: Option<NodeId>| {
                        node.map_or(0, |node| tree.size(node).cast_signed())
                    };
                    items.push(Item {
                        name: tree.name(node).to_owned(),
                        kind,
                        is_folder: tree.is_folder(node),
                        parent: next,
                        grown: bytes(new, after) - bytes(old, before),
                    });
                    both.push(before.zip(after).filter(|_| tree.is_folder(node)));
                }
            }
            next += 1;
        }
        for item in moved.pairs() {
            items[item].grown = 0;
        }
        Self::of(since, items)
    }

    /// Adds up what is in each folder. What is in a folder is together, in the
    /// same order as the folders.
    pub(crate) fn of(since: SystemTime, mut items: Vec<Item>) -> Self {
        let folders = items.iter_mut().filter(|item| item.is_changed_folder());
        folders.for_each(|folder| folder.grown = 0);
        let mut inside = vec![Inside::default(); items.len()];
        for index in (1..items.len()).rev() {
            let (parent, grown) = (items[index].parent, items[index].grown);
            let largest = inside[index].largest.max(grown.unsigned_abs());
            let folder = &mut inside[parent];
            let end = if folder.items.is_empty() {
                index + 1
            } else {
                folder.items.end
            };
            folder.items = index..end;
            folder.largest = folder.largest.max(largest);
            items[parent].grown += grown;
        }
        Self {
            since,
            items,
            inside,
        }
    }

    pub(crate) fn items(&self) -> &[Item] {
        &self.items
    }

    #[must_use]
    pub fn since(&self) -> SystemTime {
        self.since
    }

    /// `below` is the folder's path from the one that was scanned.
    #[must_use]
    pub fn total(&self, below: &Path) -> Total {
        match self.find(below) {
            Some(folder) if self.items[folder].kind == Kind::New => Total::IsNew,
            Some(folder) if self.inside[folder].largest > 0 => {
                Total::Changed(self.items[folder].grown)
            }
            _ => Total::Unchanged,
        }
    }

    /// The `most` largest changes in a folder, at any depth, largest first.
    #[must_use]
    pub fn list(&self, below: &Path, most: usize) -> Vec<Change> {
        let mut found = Vec::new();
        let mut waiting = Vec::from_iter(self.find(below));
        while let Some(folder) = waiting.pop() {
            for item in self.inside[folder].items.clone() {
                let (grown, largest) = (self.items[item].grown, self.inside[item].largest);
                if largest > 0 && largest.saturating_mul(WORTH_LISTING) >= grown.unsigned_abs() {
                    waiting.push(item);
                } else if grown != 0 {
                    found.push(item);
                }
            }
        }
        found.sort_by_key(|&item| (Reverse(self.items[item].grown.unsigned_abs()), item));
        found.truncate(most);
        found.iter().map(|&item| self.change(item)).collect()
    }

    /// The folder at `below`, or the new one that it is in. `None` if nothing in
    /// it has changed.
    fn find(&self, below: &Path) -> Option<usize> {
        let mut folder = 0;
        for name in below {
            if self.items[folder].kind == Kind::New {
                break;
            }
            folder = self.inside[folder].items.clone().find(|&item| {
                let item = &self.items[item];
                item.name == name && item.is_folder && item.kind != Kind::Gone
            })?;
        }
        Some(folder)
    }

    fn change(&self, index: usize) -> Change {
        let item = &self.items[index];
        let above = std::iter::successors(Some(index), |&item| Some(self.items[item].parent));
        let mut names: Vec<&OsStr> = above
            .take_while(|&item| item != 0)
            .map(|item| self.items[item].name.as_os_str())
            .collect();
        names.reverse();
        Change {
            path: names.iter().collect(),
            kind: item.kind,
            is_folder: item.is_folder,
            grown: item.grown,
        }
    }
}

type Difference = (Kind, Option<NodeId>, Option<NodeId>);

/// What differs directly inside a folder that was there both times.
fn differences(old: &Tree, new: &Tree, was: NodeId, is: NodeId) -> Vec<Difference> {
    let mut before: HashMap<&OsStr, NodeId> = old
        .children(was)
        .iter()
        .map(|&node| (old.name(node), node))
        .collect();
    let mut found = Vec::new();
    for &node in new.children(is) {
        let same_name = before.get(new.name(node)).copied();
        let same = same_name.filter(|&was| old.is_folder(was) == new.is_folder(node));
        match same {
            Some(was) => {
                before.remove(new.name(node));
                if !looks_same(old, new, was, node) {
                    found.push((Kind::Changed, Some(was), Some(node)));
                }
            }
            None => found.push((Kind::New, None, Some(node))),
        }
    }
    let gone: HashSet<NodeId> = before.into_values().collect();
    let gone = old.children(was).iter().filter(|node| gone.contains(node));
    found.extend(gone.map(|&node| (Kind::Gone, Some(node), None)));
    found
}

/// Good enough to not look inside, which is what makes this quick.
fn looks_same(old: &Tree, new: &Tree, was: NodeId, is: NodeId) -> bool {
    let is_same_size = old.size(was) == new.size(is);
    let is_same_inside =
        || old.files_in(was) == new.files_in(is) && old.modified(was) == new.modified(is);
    is_same_size && (!new.is_folder(is) || is_same_inside())
}

/// The size, date and number of files, which stay as they are in a move.
type Look = (u64, u64, u64, bool);

/// Pairs up what has gone from one place and is new in another, as that takes no
/// more space. A file with several hard links can look like this too: it is
/// counted where a scan first comes across it.
#[derive(Default)]
struct Moved {
    gone: HashMap<Look, Vec<usize>>,
    new: Vec<(Look, usize)>,
}

impl Moved {
    fn note(&mut self, kind: Kind, tree: &Tree, node: NodeId, item: usize) {
        // Without a date, being the same size means little.
        let Some(modified) = tree.modified(node) else {
            return;
        };
        let look = (
            tree.size(node),
            modified,
            tree.files_in(node),
            tree.is_folder(node),
        );
        match kind {
            Kind::Gone => self.gone.entry(look).or_default().push(item),
            Kind::New => self.new.push((look, item)),
            Kind::Changed => {}
        }
    }

    fn pairs(mut self) -> Vec<usize> {
        let mut pairs = Vec::new();
        for (look, new) in self.new {
            if let Some(gone) = self.gone.get_mut(&look).and_then(Vec::pop) {
                pairs.extend([gone, new]);
            }
        }
        pairs
    }
}
