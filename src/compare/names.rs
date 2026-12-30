//! Pairs up what is in two folders by name.

use std::collections::HashMap;
use std::ffi::OsStr;

use unicode_normalization::UnicodeNormalization;

use crate::tree::{NodeId, Tree};

pub struct Pairs {
    pub both: Vec<(NodeId, NodeId)>,
    pub only_before: Vec<NodeId>,
    pub only_after: Vec<NodeId>,
}

/// Names that are just the same are paired first. Of the rest, one kind of disk
/// writes an accent as part of its letter and another as a character of its
/// own, and a copy may have other capitals.
pub fn pair(before: (&Tree, NodeId), after: (&Tree, NodeId)) -> Pairs {
    let mut pairs = Pairs {
        both: Vec::new(),
        only_before: before.0.children(before.1).to_vec(),
        only_after: after.0.children(after.1).to_vec(),
    };
    pairs.match_by(|tree, node| Some(tree.name(node)), before.0, after.0);
    if !pairs.only_before.is_empty() && !pairs.only_after.is_empty() {
        pairs.match_by(|tree, node| plain(tree.name(node)), before.0, after.0);
    }
    pairs
}

impl Pairs {
    /// Those with no key are left as they are.
    fn match_by<'a, K: std::hash::Hash + Eq>(
        &mut self,
        key: impl Fn(&'a Tree, NodeId) -> Option<K>,
        before: &'a Tree,
        after: &'a Tree,
    ) {
        let key = |tree: &'a Tree, node| Some((tree.is_folder(node), key(tree, node)?));
        let mut there: HashMap<_, Vec<NodeId>> = HashMap::new();
        // Last first, as they are taken from the end.
        for &node in self.only_after.iter().rev() {
            if let Some(key) = key(after, node) {
                there.entry(key).or_default().push(node);
            }
        }
        let count = self.both.len();
        let both = &mut self.both;
        self.only_before.retain(|&node| {
            let same = key(before, node).and_then(|key| there.get_mut(&key)?.pop());
            both.extend(same.map(|same| (node, same)));
            same.is_none()
        });
        let mut paired: Vec<NodeId> = self.both[count..].iter().map(|pair| pair.1).collect();
        paired.sort_unstable();
        self.only_after
            .retain(|node| paired.binary_search(node).is_err());
    }
}

/// A name with its accents written one way, and no capitals. `None` if it isn't
/// text, so there is no telling.
pub fn plain(name: &OsStr) -> Option<String> {
    let name = name.to_str()?;
    if name.is_ascii() {
        return Some(name.to_ascii_lowercase());
    }
    Some(name.nfd().flat_map(char::to_lowercase).nfc().collect())
}
