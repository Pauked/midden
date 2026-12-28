//! The rest of a drive: its free space, and what is in use but not in the scan.

use crate::disk::Space;
use crate::layout::{Rest, RestKind};
use crate::size;
use crate::tree::Tree;
use crate::words;

/// The parts of a drive that its files don't account for.
#[must_use]
pub fn of_drive(tree: &Tree, space: Space, is_scanning: bool, trashed: u64) -> Vec<Rest> {
    let kind = if is_scanning {
        RestKind::ToScan
    } else {
        RestKind::NotInScan
    };
    let missed = Rest {
        kind,
        size: not_found(tree, space, trashed),
    };
    let trashed = Rest {
        kind: RestKind::Trashed,
        size: trashed,
    };
    let free = Rest {
        kind: RestKind::Free,
        size: space.free,
    };
    vec![missed, trashed, free]
}

/// How much of a drive is in use by something not in the tree. Nothing if the
/// tree has more, as it can: copies that share space are each counted. What has
/// been moved to the Trash since is not a mystery, so is left out.
#[must_use]
pub fn not_found(tree: &Tree, space: Space, trashed: u64) -> u64 {
    let used = space.total.saturating_sub(space.free);
    used.saturating_sub(tree.size(tree.root()) + trashed)
}

/// What to call a part of the disk that is not a file.
#[must_use]
pub fn name(kind: RestKind) -> String {
    let name = match kind {
        RestKind::Free => "Free space",
        RestKind::ToScan => "Still to scan",
        RestKind::NotInScan => "Not in this scan",
        RestKind::Trashed => "Moved to the Trash",
    };
    words::localised(name)
}

#[must_use]
pub fn explain(rest: Rest) -> String {
    let about = match rest.kind {
        RestKind::Free | RestKind::ToScan => "",
        RestKind::Trashed => ": empty the Trash to get it back",
        RestKind::NotInScan => {
            ": snapshots, other volumes on the same disk, and what midden may not read"
        }
    };
    let about = words::localised(about);
    format!("{}  ·  {}{about}", name(rest.kind), size::format(rest.size))
}
