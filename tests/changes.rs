//! What has changed between two scans.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use midden::cache::Cache;
use midden::changes::{Changes, Kind, Total};
use midden::tree::{FolderId, SharedTree, Tree};
use tempfile::tempdir;

type TestResult = Result<(), Box<dyn Error>>;

const SINCE: SystemTime = UNIX_EPOCH;

fn add(tree: &mut Tree, folder: FolderId, name: &str, size: u64, modified: u64) {
    let file = tree.add_file(folder, name, size);
    tree.set_modified(file, modified);
}

/// `/disk` with these files, as (path, size, date).
fn disk(files: &[(&str, u64, u64)]) -> Tree {
    let mut tree = Tree::new("/disk");
    for &(path, size, modified) in files {
        let mut folder = tree.top();
        let (above, name) = path.rsplit_once('/').unwrap_or(("", path));
        for name in above.split('/').filter(|name| !name.is_empty()) {
            let path = tree.path(folder.node()).join(name);
            let found = tree.folder_at(&path).and_then(|node| tree.folder(node));
            folder = found.unwrap_or_else(|| tree.add_folder(folder, name));
        }
        add(&mut tree, folder, name, size, modified);
    }
    tree.sort();
    tree
}

fn listed(changes: &Changes, folder: &str) -> Vec<(String, Kind, i64)> {
    let list = changes.list(Path::new(folder), 100).into_iter();
    list.map(|change| (change.path.display().to_string(), change.kind, change.grown))
        .collect()
}

fn row(path: &str, kind: Kind, grown: i64) -> (String, Kind, i64) {
    (path.to_owned(), kind, grown)
}

#[test]
fn lists_what_is_new_gone_or_another_size_largest_first() {
    let old = disk(&[("a/log", 100, 1), ("a/same", 50, 1), ("b/film", 900, 2)]);
    let new = disk(&[
        ("a/log", 400, 5),
        ("a/same", 50, 1),
        ("c/d/x", 300, 6),
        ("c/d/y", 300, 7),
    ]);
    let changes = Changes::between(&old, &new, SINCE);
    // A new or missing folder is one change, whatever is in it.
    let all = [
        row("b", Kind::Gone, -900),
        row("c", Kind::New, 600),
        row("a/log", Kind::Changed, 300),
    ];
    assert_eq!(listed(&changes, ""), all);
    assert_eq!(listed(&changes, "a"), all[2..]);
    let total = |folder: &str| changes.total(Path::new(folder));
    assert_eq!(listed(&changes, "c/d"), []);
    assert_eq!(total("c/d"), Total::IsNew);
    assert_eq!(listed(&changes, "elsewhere"), []);
    assert_eq!(total("elsewhere"), Total::Unchanged);
    assert_eq!(total(""), Total::Changed(-900 + 600 + 300));
}

#[test]
fn many_small_changes_are_one_until_their_folder_is_opened() {
    let names: Vec<String> = (0..30)
        .map(|number| format!("top/cache/{number:02}"))
        .collect();
    let small = names.iter().map(|name| (name.as_str(), 10, 5));
    let old = disk(&[("top/cache/kept", 5, 1), ("top/film", 5, 1)]);
    let kept = [("top/cache/kept", 5, 1), ("top/film", 405, 5)];
    let new: Vec<_> = kept.into_iter().chain(small).collect();
    let changes = Changes::between(&old, &disk(&new), SINCE);
    let rows = [
        row("top/film", Kind::Changed, 400),
        row("top/cache", Kind::Changed, 300),
    ];
    assert_eq!(listed(&changes, ""), rows);
    assert_eq!(listed(&changes, "top/cache").len(), 30);
}

#[test]
fn changes_that_cancel_out_are_still_listed() {
    let old = disk(&[("a/one", 500, 1), ("a/two", 100, 1)]);
    let new = disk(&[("a/one", 100, 2), ("a/two", 500, 3)]);
    let changes = Changes::between(&old, &new, SINCE);
    assert_eq!(listed(&changes, "").len(), 2);
}

#[test]
fn something_moved_or_renamed_is_not_a_change() {
    let old = disk(&[
        ("a/film", 500, 7),
        ("b/x/1", 10, 8),
        ("b/x/2", 20, 9),
        ("n", 1, 1),
    ]);
    let new = disk(&[
        ("c/reel", 500, 7),
        ("y/1", 10, 8),
        ("y/2", 20, 9),
        ("n", 2, 2),
    ]);
    let changes = Changes::between(&old, &new, SINCE);
    assert_eq!(listed(&changes, ""), [row("n", Kind::Changed, 1)]);
}

#[test]
fn they_are_kept_with_the_scan_they_go_with() -> TestResult {
    let folder = tempdir()?;
    let cache = Cache::new(folder.path().join("scans"));
    let old = disk(&[("a/log", 100, 1), ("a/more", 9, 1), ("b/film", 900, 2)]);
    let new = disk(&[("a/log", 400, 5), ("a/more", 10, 3)]);
    let since = UNIX_EPOCH + Duration::new(1_793_437_500, 123_456_789);
    let changes = Changes::between(&old, &new, since);
    let (root, time) = (Path::new("/disk"), SystemTime::now());
    let new = SharedTree::new(new);
    cache.save(&new, 0, None, time)?;
    assert!(cache.load_changes(root).is_none());
    let without = cache.usage();
    cache.save_changes(root, &changes, time)?;
    assert_eq!(cache.load_changes(root), Some(changes));
    assert!(cache.usage().0 == 1 && cache.usage().1 > without.1);

    // Another scan has been saved since.
    cache.save(&new, 0, None, time + Duration::from_secs(1))?;
    assert!(cache.load_changes(root).is_none());
    cache.clear()?;
    assert_eq!(std::fs::read_dir(folder.path().join("scans"))?.count(), 0);
    Ok(())
}

#[test]
fn only_as_many_as_asked_for_are_listed() {
    let old = disk(&[("n", 1, 1)]);
    let new = disk(&[("n", 1, 1), ("a", 5, 2), ("b", 9, 3), ("c", 7, 4)]);
    let changes = Changes::between(&old, &new, SINCE);
    assert_eq!(changes.total(Path::new("")), Total::Changed(21));
    let list = changes.list(Path::new(""), 2).into_iter();
    let paths: Vec<PathBuf> = list.map(|change| change.path).collect();
    assert_eq!(paths, [PathBuf::from("b"), PathBuf::from("c")]);
}
