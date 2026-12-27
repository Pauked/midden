//! The largest files in a folder, at any depth.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::tree::{NodeId, Tree};

/// The `count` largest files, largest first. Quick even on a whole drive: a
/// folder is no smaller than any file in it, so most are never looked into.
#[must_use]
pub fn files(tree: &Tree, folder: NodeId, count: usize) -> Vec<NodeId> {
    // Of the same size, folders come first, so that the files in them are in the
    // running before any is taken.
    let entry = |node: NodeId| {
        let name = Reverse(tree.name(node));
        (tree.size(node), tree.is_folder(node), name, Reverse(node))
    };
    let mut largest = BinaryHeap::from([entry(folder)]);
    let mut found = Vec::new();
    while found.len() < count
        && let Some((_, is_folder, _, Reverse(node))) = largest.pop()
    {
        if is_folder {
            largest.extend(tree.children(node).iter().map(|&child| entry(child)));
        } else {
            found.push(node);
        }
    }
    found
}
