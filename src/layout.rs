//! Turns a folder into rectangles, the way SpaceMonger did.
//!
//! 1. Take the folder's items, largest first.
//! 2. Deal them into two groups, each item going to whichever group is smaller
//!    so far.
//! 3. Cut the rectangle in two across its longer side, in proportion to the
//!    groups' sizes.
//! 4. Do the same to each half until it holds one item, or is too small to
//!    split.
//! 5. An item that is a folder gets a title strip and a border, and its own
//!    contents are laid out inside.
//!
//! Everything is in whole pixels, so neighbours meet exactly.

use crate::tree::{NodeId, Tree};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Sizes in pixels. Scale them up for a high-density screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// Gap between a folder's edge and its contents: left, right and bottom.
    pub border: i32,
    /// The same gap at the top, which holds the folder's name.
    pub header: i32,
    /// Blocks no wider than this, or no taller than `min_height`, are not
    /// split any further.
    pub min_width: i32,
    pub min_height: i32,
}

impl Style {
    /// SpaceMonger 1.4's sizes at its default density.
    pub const CLASSIC: Self = Self {
        border: 3,
        header: 12,
        min_width: 32,
        min_height: 24,
    };

    /// The same style on a screen with more pixels.
    #[must_use]
    pub fn scaled(self, scale: f32) -> Self {
        let scaled = |pixels: i32| (pixels as f32 * scale).round() as i32;
        Self {
            border: scaled(self.border),
            header: scaled(self.header),
            min_width: scaled(self.min_width),
            min_height: scaled(self.min_height),
        }
    }
}

/// Some of a disk that no file on the map accounts for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rest {
    pub kind: RestKind,
    pub size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestKind {
    Free,
    /// In use, but not found yet by a scan that is still going.
    ToScan,
    /// In use, but not found by a finished scan.
    NotInScan,
    /// Moved to the Trash since the scan, so still in use.
    Trashed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    File(NodeId),
    Folder(NodeId),
    /// Part of the disk that is not a file or folder.
    Rest(Rest),
    /// One or more items with no room to show them separately, and the largest.
    TooSmall(NodeId),
}

impl Content {
    #[must_use]
    pub fn node(self) -> Option<NodeId> {
        match self {
            Self::File(node) | Self::Folder(node) => Some(node),
            Self::Rest(_) | Self::TooSmall(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub rect: Rect,
    /// How deep the item is on the disk, not on the screen, so that a folder
    /// keeps its colour when zoomed.
    pub depth: usize,
    pub content: Content,
}

/// Lays out the contents of `folder` in `area`. A folder's block comes before
/// the blocks inside it, so drawing them in order is right.
#[must_use]
pub fn classic(tree: &Tree, folder: NodeId, area: Rect, style: &Style) -> Vec<Block> {
    let mut layout = Classic {
        tree,
        style,
        blocks: Vec::new(),
    };
    layout.contents(folder, area, tree.depth(folder));
    layout.blocks
}

/// The same for a whole disk, with the rest of it beside the files, so that they
/// keep their arrangement however full the disk is.
#[must_use]
pub fn whole_disk(
    tree: &Tree,
    folder: NodeId,
    area: Rect,
    style: &Style,
    rests: &[Rest],
) -> Vec<Block> {
    let size = |rests: &[Rest]| rests.iter().map(|rest| rest.size).sum();
    let (files, mut left) = area.cut(tree.size(folder), size(rests));
    let mut blocks = classic(tree, folder, files, style);
    for (index, &rest) in rests.iter().enumerate() {
        let (rect, after) = left.cut(rest.size, size(&rests[index + 1..]));
        left = after;
        if rest.size > 0 && !rect.is_empty() {
            blocks.push(Block {
                rect,
                depth: tree.depth(folder),
                content: Content::Rest(rest),
            });
        }
    }
    blocks
}

/// The innermost block at a point.
#[must_use]
pub fn block_at(blocks: &[Block], x: i32, y: i32) -> Option<&Block> {
    blocks.iter().rev().find(|block| block.rect.contains(x, y))
}

struct Classic<'a> {
    tree: &'a Tree,
    style: &'a Style,
    blocks: Vec<Block>,
}

impl Classic<'_> {
    fn contents(&mut self, folder: NodeId, area: Rect, depth: usize) {
        let mut items: Vec<NodeId> = self
            .tree
            .children(folder)
            .iter()
            .copied()
            .filter(|&item| self.tree.size(item) > 0)
            .collect();
        // Only costs anything during a scan: a finished tree is sorted already.
        items.sort_by(|&a, &b| self.tree.largest_first(a, b));
        self.fill(&items, area, depth);
    }

    fn fill(&mut self, items: &[NodeId], area: Rect, depth: usize) {
        let Some(&largest) = items.first().filter(|_| !area.is_empty()) else {
            return;
        };
        if area.w <= self.style.min_width || area.h <= self.style.min_height {
            self.blocks.push(Block {
                rect: area,
                depth,
                content: Content::TooSmall(largest),
            });
            return;
        }
        if let [item] = *items {
            self.item(item, area, depth);
            return;
        }
        let (first, second) = self.deal(items);
        let (first_area, second_area) = area.cut(first.size, second.size);
        self.fill(&first.items, first_area, depth);
        self.fill(&second.items, second_area, depth);
    }

    fn item(&mut self, item: NodeId, rect: Rect, depth: usize) {
        let is_folder = self.tree.is_folder(item);
        self.blocks.push(Block {
            rect,
            depth,
            content: if is_folder {
                Content::Folder(item)
            } else {
                Content::File(item)
            },
        });
        if is_folder {
            self.contents(item, rect.inside(self.style), depth + 1);
        }
    }

    /// Deals items into two groups of about the same size. This only balances
    /// well because the items are sorted, largest first.
    fn deal(&self, items: &[NodeId]) -> (Group, Group) {
        let (mut first, mut second) = (Group::default(), Group::default());
        for &item in items {
            let smaller = if first.size <= second.size {
                &mut first
            } else {
                &mut second
            };
            smaller.items.push(item);
            smaller.size += self.tree.size(item);
        }
        (first, second)
    }
}

#[derive(Default)]
struct Group {
    items: Vec<NodeId>,
    size: u64,
}

impl Rect {
    fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    fn contains(self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }

    /// Cuts across the longer side, in proportion to two sizes.
    fn cut(self, first: u64, second: u64) -> (Self, Self) {
        if self.w > self.h {
            let w = share(self.w, first, second);
            (
                Self { w, ..self },
                Self {
                    x: self.x + w,
                    w: self.w - w,
                    ..self
                },
            )
        } else {
            let h = share(self.h, first, second);
            (
                Self { h, ..self },
                Self {
                    y: self.y + h,
                    h: self.h - h,
                    ..self
                },
            )
        }
    }

    /// The room left for a folder's contents.
    fn inside(self, style: &Style) -> Self {
        Self {
            x: self.x + style.border,
            y: self.y + style.header,
            w: self.w - 2 * style.border,
            h: self.h - style.header - style.border,
        }
    }
}

/// The first group's part of a length, rounded down to a whole pixel.
fn share(length: i32, first: u64, second: u64) -> i32 {
    let total = u128::from(first) + u128::from(second);
    let part = u128::from(length.unsigned_abs()) * u128::from(first) / total.max(1);
    i32::try_from(part).unwrap_or(length)
}
