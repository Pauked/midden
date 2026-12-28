//! Going from block to block on the map with the arrow keys.

use crate::layout::{Block, Content, Rect};
use crate::tree::{NodeId, Tree};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// The block next to `from`: one in the same folder, or if `from` is at that
/// folder's edge, whatever is next to the folder. The largest item in the folder
/// on show if nothing on the map is selected.
#[must_use]
pub fn of(
    tree: &Tree,
    blocks: &[Block],
    folder: NodeId,
    from: Option<NodeId>,
    direction: Direction,
) -> Option<NodeId> {
    let start = std::iter::successors(from, |&node| tree.parent(node))
        .take_while(|&node| node != folder)
        .find(|&node| rect_of(blocks, node).is_some());
    let Some(start) = start else {
        let items = named(blocks).filter(|&(node, _)| tree.parent(node) == Some(folder));
        return items
            .map(|(node, _)| node)
            .min_by(|&a, &b| tree.largest_first(a, b));
    };
    std::iter::successors(Some(start), |&node| tree.parent(node))
        .take_while(|&node| node != folder)
        .find_map(|node| beside(tree, blocks, node, direction))
}

fn beside(tree: &Tree, blocks: &[Block], node: NodeId, direction: Direction) -> Option<NodeId> {
    let from = Way::seen(rect_of(blocks, node)?, direction);
    named(blocks)
        .filter(|&(other, _)| other != node && tree.parent(other) == tree.parent(node))
        .filter_map(|(other, rect)| Some((from.distance_to(&Way::seen(rect, direction))?, other)))
        .min()
        .map(|(_, other)| other)
}

fn named(blocks: &[Block]) -> impl Iterator<Item = (NodeId, Rect)> {
    blocks.iter().filter_map(|block| match block.content {
        Content::File(node) | Content::Folder(node) => Some((node, block.rect)),
        Content::Rest(_) | Content::TooSmall { .. } => None,
    })
}

fn rect_of(blocks: &[Block], node: NodeId) -> Option<Rect> {
    named(blocks)
        .find(|&(other, _)| other == node)
        .map(|(_, rect)| rect)
}

/// A block as seen going one way: where it starts and ends along that way, and
/// across it.
struct Way {
    along: (i32, i32),
    across: (i32, i32),
}

impl Way {
    fn seen(rect: Rect, direction: Direction) -> Self {
        let x = (rect.x, rect.x + rect.w);
        let y = (rect.y, rect.y + rect.h);
        let back = |(start, end): (i32, i32)| (-end, -start);
        let (along, across) = match direction {
            Direction::Right => (x, y),
            Direction::Left => (back(x), y),
            Direction::Down => (y, x),
            Direction::Up => (back(y), x),
        };
        Self { along, across }
    }

    /// How far on `other` is, then how far to the side of the middle. `None` if
    /// it is not in that direction.
    fn distance_to(&self, other: &Self) -> Option<(i32, i32)> {
        let gap = other.along.0 - self.along.1;
        let is_level = other.across.0 < self.across.1 && self.across.0 < other.across.1;
        let middle = i32::midpoint(self.across.0, self.across.1);
        let aside = (other.across.0 - middle).max(middle - other.across.1 + 1);
        (gap >= 0 && is_level).then_some((gap, aside.max(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Direction, of};
    use crate::layout::{Block, Content, Rect};
    use crate::tree::{NodeId, Tree};

    type TestResult = Result<(), &'static str>;

    /// `left` fills the left half, with `top` over `bottom` in it, and `right`
    /// the other.
    fn map() -> Option<(Tree, Vec<Block>, [NodeId; 4])> {
        let mut tree = Tree::new("/disk");
        let left = tree.add_folder(tree.top(), "left");
        tree.add_file(left, "top", 3);
        tree.add_file(left, "bottom", 2);
        tree.add_file(tree.top(), "right", 4);
        let find = |path: &str| tree.node_at(path.as_ref());
        let left = find("/disk/left")?;
        let (top, bottom) = (find("/disk/left/top")?, find("/disk/left/bottom")?);
        let right = find("/disk/right")?;
        let block = |content, x, y, w, h| Block {
            rect: Rect { x, y, w, h },
            depth: 1,
            content,
        };
        let blocks = vec![
            block(Content::Folder(left), 0, 0, 100, 100),
            block(Content::File(top), 3, 12, 94, 50),
            block(Content::File(bottom), 3, 62, 94, 35),
            block(Content::File(right), 100, 0, 100, 100),
        ];
        Some((tree, blocks, [left, top, bottom, right]))
    }

    #[test]
    fn goes_to_what_is_next_to_it_and_out_of_a_folder_at_its_edge() -> TestResult {
        let (tree, blocks, [left, top, bottom, right]) = map().ok_or("no map")?;
        let go = |from, direction| of(&tree, &blocks, tree.root(), Some(from), direction);
        assert_eq!(go(left, Direction::Right), Some(right));
        assert_eq!(go(right, Direction::Left), Some(left));
        assert_eq!(go(top, Direction::Down), Some(bottom));
        assert_eq!(go(bottom, Direction::Up), Some(top));
        assert_eq!(go(top, Direction::Right), Some(right));
        assert_eq!(go(right, Direction::Right), None);
        assert_eq!(go(bottom, Direction::Down), None);
        Ok(())
    }

    #[test]
    fn starts_with_the_largest() -> TestResult {
        let (tree, blocks, [left, ..]) = map().ok_or("no map")?;
        let first = of(&tree, &blocks, tree.root(), None, Direction::Up);
        assert_eq!(first, Some(left));
        Ok(())
    }
}
