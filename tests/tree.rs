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
