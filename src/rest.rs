//! The rest of a drive: its free space, and what is in use but not in the scan.

use crate::disk::Space;
use crate::layout::{Rest, RestKind};
use crate::size;
use crate::tree::Tree;

/// The parts of a drive that its files don't account for.
#[must_use]
pub fn of_drive(tree: &Tree, space: Space, is_scanning: bool) -> Vec<Rest> {
    let kind = if is_scanning {
        RestKind::ToScan
    } else {
        RestKind::NotInScan
    };
    let missed = Rest {
        kind,
        size: not_found(tree, space),
    };
    let free = Rest {
        kind: RestKind::Free,
        size: space.free,
    };
    vec![missed, free]
}

/// How much of a drive is in use by something not in the tree. Nothing if the
/// tree has more, as it can: copies that share space are each counted.
#[must_use]
pub fn not_found(tree: &Tree, space: Space) -> u64 {
    let used = space.total.saturating_sub(space.free);
    used.saturating_sub(tree.size(tree.root()))
}

/// What to call a part of the disk that is not a file.
#[must_use]
pub fn name(kind: RestKind) -> &'static str {
    match kind {
        RestKind::Free => "Free space",
        RestKind::ToScan => "Still to scan",
        RestKind::NotInScan => "Not in this scan",
    }
}

#[must_use]
pub fn explain(rest: Rest) -> String {
    let about = match rest.kind {
        RestKind::Free | RestKind::ToScan => "",
        RestKind::NotInScan => {
            ": snapshots, other volumes on the same disk, and what midden may not read"
        }
    };
    format!("{}  ·  {}{about}", name(rest.kind), size::format(rest.size))
}
