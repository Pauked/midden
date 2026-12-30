//! What is missing from one tree that is in another.

use std::path::PathBuf;

use midden::compare::{Comparison, Side, What};
use midden::tree::{FolderId, NodeId, Tree};

/// A file of `length` bytes that takes up whole blocks, as most do.
fn file(tree: &mut Tree, folder: FolderId, name: &str, length: u64) -> NodeId {
    let file = tree.add_file(folder, name, length.next_multiple_of(4096));
    tree.set_length(file, length);
    file
}

fn tree(root: &str) -> Tree {
    Tree::new(root).with_details()
}

fn side(tree: &Tree) -> Side<'_> {
    Side {
        tree,
        folder: tree.root(),
        unreadable: &[],
    }
}

/// Where each difference is, below the folder compared.
fn found(comparison: &Comparison, before: &Tree) -> Vec<(What, String)> {
    let path = |node| before.path(node).display().to_string();
    let differences = comparison.differences.iter();
    differences
        .map(|found| (found.what, path(found.node)))
        .collect()
}

#[test]
fn lists_what_is_missing_or_another_size_whatever_the_top_is_called() {
    let mut before = tree("/Volumes/Gone/Files");
    let films = before.add_folder(before.top(), "films");
    file(&mut before, films, "same", 5_000);
    file(&mut before, films, "cut short", 5_001);
    file(&mut before, films, "missing", 7_000);
    let photos = before.add_folder(before.top(), "photos");
    let year = before.add_folder(photos, "2019");
    file(&mut before, year, "a", 10);
    file(&mut before, year, "b", 20);

    let mut after = tree("/Volumes/Spare/Files-Mirror");
    let films = after.add_folder(after.top(), "films");
    file(&mut after, films, "same", 5_000);
    // The same space on the disk, but not the same file.
    file(&mut after, films, "cut short", 5_000);
    file(&mut after, films, "extra", 1);
    let new = after.add_folder(after.top(), "new");
    file(&mut after, new, "c", 30);
    file(&mut after, new, "d", 40);

    let comparison = Comparison::between(side(&before), side(&after));
    assert_eq!(
        found(&comparison, &before),
        [
            (
                What::Different,
                "/Volumes/Gone/Files/films/cut short".into()
            ),
            (What::Missing, "/Volumes/Gone/Files/films/missing".into()),
            // Once, for all that is in it.
            (What::Missing, "/Volumes/Gone/Files/photos".into()),
        ]
    );
    let missing = comparison.total(What::Missing);
    assert_eq!((missing.files, missing.bytes), (3, 7_030));
    assert_eq!(comparison.same, 1);
    let extra = comparison.extra.iter();
    let extra: Vec<_> = extra
        .map(|found| (after.path(found.node), found.total.files, found.total.bytes))
        .collect();
    let mirror = PathBuf::from("/Volumes/Spare/Files-Mirror");
    assert_eq!(
        extra,
        [
            (mirror.join("films/extra"), 1, 1),
            (mirror.join("new"), 2, 70)
        ]
    );
    assert!(!comparison.is_all_there());
}

#[test]
fn accents_and_capitals_are_not_differences() {
    let mut before = tree("/a");
    // é as one character, and as an e with an accent after it.
    let cafe = before.add_folder(before.top(), "Caf\u{e9}");
    file(&mut before, cafe, "R\u{e9}sum\u{e9}.TXT", 5);
    file(&mut before, cafe, "\u{212b}ngstr\u{f6}m", 6);
    let mut after = tree("/b");
    let cafe = after.add_folder(after.top(), "cafe\u{301}");
    file(&mut after, cafe, "re\u{301}sume\u{301}.txt", 5);
    file(&mut after, cafe, "A\u{30a}ngstro\u{308}m", 6);

    let comparison = Comparison::between(side(&before), side(&after));
    assert_eq!(found(&comparison, &before), []);
    assert_eq!(comparison.same, 2);
    assert_eq!(comparison.extra, []);
    assert!(comparison.is_all_there());
}

#[test]
fn names_that_differ_only_in_capitals_are_each_looked_for() {
    let mut before = tree("/a");
    let top = before.top();
    file(&mut before, top, "note", 5);
    file(&mut before, top, "Note", 6);
    let mut after = tree("/b");
    let top = after.top();
    file(&mut after, top, "Note", 6);
    let comparison = Comparison::between(side(&before), side(&after));
    assert_eq!(
        found(&comparison, &before),
        [(What::Missing, "/a/note".into())]
    );
}

#[test]
fn a_file_is_not_a_folder_of_the_same_name() {
    let mut before = tree("/a");
    let top = before.top();
    file(&mut before, top, "thing", 5);
    let mut after = tree("/b");
    after.add_folder(after.top(), "thing");
    let comparison = Comparison::between(side(&before), side(&after));
    assert_eq!(comparison.total(What::Missing).files, 1);
}

#[test]
fn what_could_not_be_read_is_not_called_missing() {
    let mut before = tree("/a");
    let top = before.top();
    for name in ["shut", "cloud", "never read"] {
        let folder = before.add_folder(top, name);
        file(&mut before, folder, "inside", 5);
    }
    before.add_unknown_folder(top, "not in the scan");
    file(&mut before, top, "odd", 5);
    let mut after = tree("/b");
    let top = after.top();
    after.add_folder(top, "SHUT");
    after.add_unknown_folder(top, "cloud");
    after.add_folder(top, "not in the scan");
    let unreadable = ["/b/SHUT", "/b/odd", "/b/never read"].map(PathBuf::from);
    let after = Side {
        unreadable: &unreadable,
        ..side(&after)
    };
    let comparison = Comparison::between(side(&before), after);
    let what = comparison.differences.iter().map(|found| found.what);
    assert_eq!(what.collect::<Vec<_>>(), [What::Unknown; 5]);
    assert_eq!(comparison.total(What::Unknown).files, 4);
    assert!(!comparison.is_all_there());
}

#[test]
fn a_folder_the_first_scan_could_not_read_is_not_called_the_same() {
    let mut before = tree("/a");
    before.add_folder(before.top(), "shut");
    let after = {
        let mut after = tree("/b");
        let top = after.top();
        let shut = after.add_folder(top, "shut");
        file(&mut after, shut, "may not be new", 5);
        file(&mut after, top, "odd", 5);
        after
    };
    let unreadable = [PathBuf::from("/a/shut"), PathBuf::from("/a/odd")];
    let before_side = Side {
        unreadable: &unreadable,
        ..side(&before)
    };
    let comparison = Comparison::between(before_side, side(&after));
    assert_eq!(
        found(&comparison, &before),
        [(What::Unknown, "/a/shut".into())]
    );
    // Nor is what is there now called new.
    assert_eq!(comparison.extra, []);
    // It has no place in the scan, only a path.
    assert_eq!(comparison.unnamed, [PathBuf::from("/a/odd")]);
    assert!(!comparison.is_all_there());
}

#[test]
fn without_lengths_space_on_disk_is_only_a_hint() {
    let mut before = Tree::new("/a");
    let top = before.top();
    before.add_file(top, "same", 8_192);
    before.add_file(top, "squeezed since", 8_192);
    before.add_file(top, "another size", 8_192);
    let mut after = tree("/b");
    let top = after.top();
    file(&mut after, top, "same", 5_000);
    let squeezed = after.add_file(top, "squeezed since", 4_096);
    after.set_length(squeezed, 8_000);
    file(&mut after, top, "another size", 9_000);
    let comparison = Comparison::between(side(&before), side(&after));
    assert_eq!(
        found(&comparison, &before),
        [(What::MayDiffer, "/a/another size".into())]
    );
    assert_eq!(comparison.same, 2);
}

#[test]
fn only_the_folders_chosen_are_compared() {
    let mut before = tree("/a");
    let top = before.top();
    file(&mut before, top, "elsewhere", 5);
    let inner = before.add_folder(top, "Dropped");
    file(&mut before, inner, "note", 5);
    let mut after = tree("/b");
    let other = after.add_folder(after.top(), "Dropped-Mirror");
    file(&mut after, other, "note", 5);
    let of = |tree, folder: FolderId| Side {
        folder: folder.node(),
        ..side(tree)
    };
    let comparison = Comparison::between(of(&before, inner), of(&after, other));
    assert!(comparison.is_all_there());
    assert_eq!(comparison.same, 1);
}
