use midden::tree::TreeBuilder;

#[test]
fn folder_sizes_add_up_through_every_level() {
    let mut builder = TreeBuilder::new("disk");
    let outer = builder.add_folder(builder.root(), "outer");
    let inner = builder.add_folder(outer, "inner");
    builder.add_file(inner, "a", 5);
    builder.add_file(outer, "b", 7);
    builder.add_file(builder.root(), "c", 11);
    let tree = builder.finish();

    assert_eq!(tree.size(inner.node()), 5);
    assert_eq!(tree.size(outer.node()), 12);
    assert_eq!(tree.size(tree.root()), 23);
}

#[test]
fn children_are_largest_first_and_ties_go_by_name() {
    let mut builder = TreeBuilder::new("disk");
    let root = builder.root();
    let folder = builder.add_folder(root, "folder");
    builder.add_file(folder, "inside", 50);
    let zebra = builder.add_file(root, "zebra", 10);
    let apple = builder.add_file(root, "apple", 10);
    let big = builder.add_file(root, "big", 90);
    let tree = builder.finish();

    assert_eq!(
        tree.children(tree.root()),
        [big, folder.node(), apple, zebra]
    );
}
