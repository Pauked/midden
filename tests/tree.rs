use std::path::Path;

use midden::tree::Tree;

#[test]
fn folder_sizes_are_right_as_soon_as_a_file_is_added() {
    let mut tree = Tree::new("disk");
    let outer = tree.add_folder(tree.top(), "outer");
    let inner = tree.add_folder(outer, "inner");
    tree.add_file(inner, "a", 5);
    tree.add_file(outer, "b", 7);
    tree.add_file(tree.top(), "c", 11);

    assert_eq!(tree.size(inner.node()), 5);
    assert_eq!(tree.size(outer.node()), 12);
    assert_eq!(tree.size(tree.root()), 23);
    assert_eq!(tree.files(), 3);
}

#[test]
fn children_are_largest_first_and_ties_go_by_name() {
    let mut tree = Tree::new("disk");
    let root = tree.top();
    let folder = tree.add_folder(root, "folder");
    tree.add_file(folder, "inside", 50);
    let zebra = tree.add_file(root, "zebra", 10);
    let apple = tree.add_file(root, "apple", 10);
    let big = tree.add_file(root, "big", 90);
    tree.sort();

    assert_eq!(
        tree.children(tree.root()),
        [big, folder.node(), apple, zebra]
    );
}

#[test]
fn finds_which_item_in_a_folder_holds_something_deeper() {
    let mut tree = Tree::new("disk");
    let outer = tree.add_folder(tree.top(), "outer");
    let inner = tree.add_folder(outer, "inner");
    let file = tree.add_file(inner, "file", 5);

    assert_eq!(tree.item_holding(tree.root(), file), Some(outer.node()));
    assert_eq!(tree.item_holding(inner.node(), file), Some(file));
    assert_eq!(tree.item_holding(inner.node(), outer.node()), None);
}

#[test]
fn finds_a_folder_by_its_path() {
    let mut tree = Tree::new("/disk");
    let outer = tree.add_folder(tree.top(), "outer");
    let inner = tree.add_folder(outer, "inner");
    tree.add_file(outer, "file", 5);

    let at = |path: &str| tree.folder_at(Path::new(path));
    assert_eq!(at("/disk"), Some(tree.root()));
    assert_eq!(at("/disk/outer/inner/"), Some(inner.node()));
    assert_eq!(at("/disk/outer/file"), None);
    assert_eq!(at("/disk/missing"), None);
    assert_eq!(at("/diskette"), None);
}

#[test]
fn removing_a_folder_takes_its_size_files_and_date_from_those_above() {
    let mut tree = Tree::new("/disk");
    let films = tree.add_folder(tree.top(), "films");
    let old = tree.add_folder(films, "old");
    let reel = tree.add_file(old, "reel", 500);
    let still = tree.add_file(films, "still", 100);
    let note = tree.add_file(tree.top(), "note", 300);
    for (file, changed) in [(reel, 90), (still, 20), (note, 50)] {
        tree.set_modified(file, changed);
    }
    tree.sort();
    assert_eq!(tree.modified(films.node()), Some(90));
    assert_eq!(tree.children(tree.root()), [films.node(), note]);

    tree.remove(old.node());
    assert!(tree.is_gone(reel));
    assert_eq!(
        (tree.size(films.node()), tree.files_in(films.node())),
        (100, 1)
    );
    assert_eq!((tree.size(tree.root()), tree.files()), (400, 2));
    assert_eq!(tree.modified(films.node()), Some(20));
    assert_eq!(tree.modified(tree.root()), Some(50));
    // Still largest first.
    assert_eq!(tree.children(tree.root()), [note, films.node()]);
    assert_eq!(tree.nodes().count(), 4);

    // The whole of what was scanned can't go, nor can anything go twice.
    tree.remove(old.node());
    tree.remove(tree.root());
    assert_eq!(tree.size(tree.root()), 400);
}

#[test]
fn names_come_back_exactly_as_they_were_added() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let mut tree = Tree::new("/disk");
    let long = "l".repeat(765);
    let odd = OsStr::from_bytes(b"not \xff utf-8");
    let folder = tree.add_folder(tree.top(), "folder");
    let gone = tree.add_file(folder, "gone", 1);
    let after = tree.add_file(tree.top(), &long, 2);
    let empty = tree.add_file(folder, "", 3);
    let last = tree.add_file(tree.top(), odd, 4);
    tree.remove(gone);
    tree.sort();

    assert_eq!(tree.name(tree.root()), "/disk");
    assert_eq!(tree.name(folder.node()), "folder");
    assert_eq!(tree.name(after), long.as_str());
    assert_eq!(tree.name(empty), "");
    assert_eq!(tree.name(last), odd);
    assert_eq!(tree.children(after), []);
    assert_eq!(tree.children(folder.node()), [empty]);
}

#[test]
fn a_tree_says_when_it_is_full() {
    let mut tree = Tree::with_limit("disk", 3);
    let folder = tree.add_folder(tree.top(), "folder");
    assert!(tree.has_room());
    tree.add_file(folder, "file", 5);
    assert!(!tree.has_room());
    assert!(Tree::new("disk").has_room());
}
