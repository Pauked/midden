use midden::layout::{Block, Content, Rect, Style, block_at, classic};
use midden::tree::{Tree, TreeBuilder};

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

fn files(sizes: &[u64]) -> Tree {
    let mut builder = TreeBuilder::new("disk");
    for (index, &size) in sizes.iter().enumerate() {
        builder.add_file(builder.root(), format!("file {index:04}"), size);
    }
    builder.finish()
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
fn a_folder_keeps_room_for_its_title_and_border() {
    let mut builder = TreeBuilder::new("disk");
    let folder = builder.add_folder(builder.root(), "folder");
    let file = builder.add_file(folder, "file", 10);
    let blocks = lay_out(&builder.finish(), rect(0, 0, 200, 100));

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
    let blocks = lay_out(&files(&[1000, 10, 5, 5]), rect(0, 0, 100, 100));
    assert_eq!(rects(&blocks), [rect(0, 0, 100, 98), rect(0, 98, 100, 2)]);
    assert_eq!(blocks[1].content, Content::TooSmall);
}

#[test]
fn empty_files_and_folders_take_no_space() {
    let mut builder = TreeBuilder::new("disk");
    let file = builder.add_file(builder.root(), "file", 10);
    builder.add_file(builder.root(), "empty file", 0);
    builder.add_folder(builder.root(), "empty folder");
    let blocks = lay_out(&builder.finish(), rect(0, 0, 100, 100));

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
    let mut builder = TreeBuilder::new("disk");
    let outer = builder.add_folder(builder.root(), "outer");
    let inner = builder.add_folder(outer, "inner");
    builder.add_file(inner, "file", 10);
    let tree = builder.finish();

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
    let mut builder = TreeBuilder::new("disk");
    let folder = builder.add_folder(builder.root(), "folder");
    let file = builder.add_file(folder, "file", 10);
    let blocks = lay_out(&builder.finish(), rect(0, 0, 200, 100));
    let at = |x, y| block_at(&blocks, x, y).map(|block| block.content);

    assert_eq!(at(50, 5), Some(Content::Folder(folder.node())));
    assert_eq!(at(50, 50), Some(Content::File(file)));
    assert_eq!(at(199, 50), Some(Content::Folder(folder.node())));
    assert_eq!(at(200, 50), None);
}
