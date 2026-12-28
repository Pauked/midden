use std::sync::atomic::AtomicBool;

use midden::find::{Found, Pattern};
use midden::layout::{Block, Content, Rect, Rest, RestKind, Style, block_at, classic, whole_disk};
use midden::tree::Tree;

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

fn files(sizes: &[u64]) -> Tree {
    let mut tree = Tree::new("disk");
    for (index, &size) in sizes.iter().enumerate() {
        tree.add_file(tree.top(), format!("file {index:04}"), size);
    }
    tree
}

fn lay_out(tree: &Tree, area: Rect) -> Vec<Block> {
    classic(tree, tree.root(), area, &Style::CLASSIC)
}

fn rects(blocks: &[Block]) -> Vec<Rect> {
    blocks.iter().map(|block| block.rect).collect()
}

#[test]
fn a_wide_area_is_cut_side_by_side() {
    let blocks = lay_out(&files(&[10, 10]), rect(0, 0, 200, 100));
    assert_eq!(
        rects(&blocks),
        [rect(0, 0, 100, 100), rect(100, 0, 100, 100)]
    );
}

#[test]
fn a_tall_area_is_cut_top_and_bottom() {
    let blocks = lay_out(&files(&[30, 10]), rect(0, 0, 100, 200));
    assert_eq!(
        rects(&blocks),
        [rect(0, 0, 100, 150), rect(0, 150, 100, 50)]
    );
}

#[test]
fn each_item_goes_to_the_smaller_group() {
    // 50 | 30 + 20: the left half is one file, the right half is cut again.
    let blocks = lay_out(&files(&[20, 50, 30]), rect(0, 0, 200, 100));
    assert_eq!(
        rects(&blocks),
        [
            rect(0, 0, 100, 100),
            rect(100, 0, 100, 60),
            rect(100, 60, 100, 40)
        ]
    );
}

#[test]
fn a_tree_still_being_scanned_looks_the_same_as_a_sorted_one() {
    let area = rect(0, 0, 640, 480);
    let mut tree = files(&[1, 700, 20, 700, 5, 300, 90]);
    let unsorted = lay_out(&tree, area);
    tree.sort();
    assert_eq!(unsorted, lay_out(&tree, area));
}

#[test]
fn a_folder_keeps_room_for_its_title_and_border() {
    let mut tree = Tree::new("disk");
    let folder = tree.add_folder(tree.top(), "folder");
    let file = tree.add_file(folder, "file", 10);
    let blocks = lay_out(&tree, rect(0, 0, 200, 100));

    assert_eq!(
        blocks,
        [
            Block {
                rect: rect(0, 0, 200, 100),
                depth: 0,
                content: Content::Folder(folder.node()),
            },
            Block {
                rect: rect(3, 12, 194, 85),
                depth: 1,
                content: Content::File(file),
            },
        ]
    );
}

#[test]
fn items_without_room_share_one_block() {
    // 100 * 1000 / 1020 leaves the three small files a 2 pixel strip.
    let tree = files(&[1000, 10, 5, 5]);
    let blocks = lay_out(&tree, rect(0, 0, 100, 100));
    assert_eq!(rects(&blocks), [rect(0, 0, 100, 98), rect(0, 98, 100, 2)]);
    let largest = tree.children(tree.root())[1];
    let content = Content::TooSmall {
        largest,
        has_found: false,
    };
    assert_eq!(blocks[1].content, content);
}

#[test]
fn a_shared_block_knows_whether_anything_in_it_was_found() -> Result<(), &'static str> {
    // The film is on the disk either way, but only once in the shared block,
    // where it is not the largest.
    for (large, small, is_there) in [("film.mkv", "notes", false), ("notes", "film.mkv", true)] {
        let mut tree = files(&[10, 5]);
        tree.add_file(tree.top(), large, 1000);
        let folder = tree.add_folder(tree.top(), "folder");
        tree.add_file(folder, small, 5);
        tree.sort();
        let pattern = Pattern::new(".mkv").ok_or("no pattern")?;
        let found = Found::look(&tree, &pattern, &AtomicBool::new(false)).ok_or("it stopped")?;
        let area = rect(0, 0, 100, 100);
        let blocks = whole_disk(&tree, tree.root(), area, &Style::CLASSIC, &[], Some(&found));
        let shared = blocks.iter().find_map(|block| match block.content {
            Content::TooSmall { has_found, .. } => Some(has_found),
            _ => None,
        });
        assert_eq!(shared, Some(is_there));
    }
    Ok(())
}

#[test]
fn empty_files_and_folders_take_no_space() {
    let mut tree = Tree::new("disk");
    let file = tree.add_file(tree.top(), "file", 10);
    tree.add_file(tree.top(), "empty file", 0);
    tree.add_folder(tree.top(), "empty folder");
    let blocks = lay_out(&tree, rect(0, 0, 100, 100));

    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].content, Content::File(file));
}

#[test]
fn nothing_is_drawn_for_an_empty_disk_or_a_closed_window() {
    assert!(lay_out(&files(&[]), rect(0, 0, 100, 100)).is_empty());
    assert!(lay_out(&files(&[0, 0]), rect(0, 0, 100, 100)).is_empty());
    assert!(lay_out(&files(&[10]), rect(0, 0, 0, 100)).is_empty());
}

#[test]
fn zooming_in_keeps_the_real_depth() {
    let mut tree = Tree::new("disk");
    let outer = tree.add_folder(tree.top(), "outer");
    let inner = tree.add_folder(outer, "inner");
    tree.add_file(inner, "file", 10);

    let whole = lay_out(&tree, rect(0, 0, 400, 300));
    let zoomed = classic(&tree, inner.node(), rect(0, 0, 400, 300), &Style::CLASSIC);
    assert_eq!(whole.last().map(|block| block.depth), Some(2));
    assert_eq!(zoomed.last().map(|block| block.depth), Some(2));
}

#[test]
fn blocks_tile_the_area_without_gaps_or_overlaps() {
    let sizes: Vec<u64> = (1..=500).map(|n| n * 7919 % 1009 + 1).collect();
    let blocks = lay_out(&files(&sizes), rect(0, 0, 640, 480));

    let mut covered = vec![0_u8; 640 * 480];
    for Rect { x, y, w, h } in rects(&blocks) {
        for row in y..y + h {
            for column in x..x + w {
                covered[(row * 640 + column) as usize] += 1;
            }
        }
    }
    assert!(blocks.len() > 100);
    assert!(covered.iter().all(|&times| times == 1));
}

#[test]
fn very_large_sizes_do_not_overflow() {
    let blocks = lay_out(
        &files(&[u64::MAX / 4, u64::MAX / 4]),
        rect(0, 0, 8000, 4000),
    );
    assert_eq!(
        rects(&blocks),
        [rect(0, 0, 4000, 4000), rect(4000, 0, 4000, 4000)]
    );
}

#[test]
fn pointing_finds_the_innermost_block() {
    let mut tree = Tree::new("disk");
    let folder = tree.add_folder(tree.top(), "folder");
    let file = tree.add_file(folder, "file", 10);
    let blocks = lay_out(&tree, rect(0, 0, 200, 100));
    let at = |x, y| block_at(&blocks, x, y).map(|block| block.content);

    assert_eq!(at(50, 5), Some(Content::Folder(folder.node())));
    assert_eq!(at(50, 50), Some(Content::File(file)));
    assert_eq!(at(199, 50), Some(Content::Folder(folder.node())));
    assert_eq!(at(200, 50), None);
}

#[test]
fn the_rest_of_the_disk_goes_beside_the_files_in_proportion() {
    let tree = files(&[300, 100]);
    let area = rect(0, 0, 1000, 500);
    let rests = [
        Rest {
            kind: RestKind::NotInScan,
            size: 100,
        },
        Rest {
            kind: RestKind::Free,
            size: 500,
        },
    ];
    let blocks = whole_disk(&tree, tree.root(), area, &Style::CLASSIC, &rests, None);
    let files_area = rect(0, 0, 400, 500);
    let files = classic(&tree, tree.root(), files_area, &Style::CLASSIC);
    let (in_files, beside) = blocks.split_at(files.len());
    assert_eq!(in_files, files);
    let beside: Vec<_> = beside
        .iter()
        .map(|block| (block.content, block.rect))
        .collect();
    assert_eq!(
        beside,
        [
            (Content::Rest(rests[0]), rect(400, 0, 100, 500)),
            (Content::Rest(rests[1]), rect(500, 0, 500, 500)),
        ]
    );
}

#[test]
fn a_full_disk_leaves_no_block_for_the_rest() {
    let tree = files(&[300, 100]);
    let area = rect(0, 0, 1000, 500);
    let rests = [Rest {
        kind: RestKind::Free,
        size: 0,
    }];
    let blocks = whole_disk(&tree, tree.root(), area, &Style::CLASSIC, &rests, None);
    assert_eq!(blocks, classic(&tree, tree.root(), area, &Style::CLASSIC));
}
