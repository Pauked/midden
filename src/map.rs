//! Draws the blocks: flat colours with a light and a dark edge, as SpaceMonger
//! had them.

use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, StrokeKind, pos2, vec2};

use crate::colour::{self, ColourBy};
use crate::layout::{self, Block, Content, RestKind};
use crate::rest;
use crate::selection::Selection;
use crate::size;
use crate::tree::{NodeId, Tree};

const FREE: Color32 = Color32::from_rgb(58, 62, 68);
const NOT_FOUND: Color32 = Color32::from_rgb(112, 100, 92);
const FONT: FontId = FontId::proportional(10.0);
/// A file block at least this big, in points, shows its size under its name.
const ROOM_FOR_SIZE: (f32, f32) = (48.0, 36.0);

/// Places blocks, which are in whole pixels, on the screen, which is in points.
pub struct Screen {
    pub origin: Pos2,
    pub pixels_per_point: f32,
}

impl Screen {
    #[must_use]
    pub fn pixel_at(&self, point: Pos2) -> (i32, i32) {
        let offset = (point - self.origin) * self.pixels_per_point;
        (offset.x.floor() as i32, offset.y.floor() as i32)
    }

    fn rect(&self, rect: layout::Rect) -> Rect {
        let corner = vec2(rect.x as f32, rect.y as f32) / self.pixels_per_point;
        let size = vec2(rect.w as f32, rect.h as f32) / self.pixels_per_point;
        Rect::from_min_size(self.origin + corner, size)
    }
}

/// Outlines one item's block, if it has one, to find it from the list.
pub fn paint_outline(painter: &Painter, screen: &Screen, blocks: &[Block], node: NodeId) {
    let mut blocks = blocks.iter();
    if let Some(block) = blocks.find(|block| block.content.node() == Some(node)) {
        let rect = screen.rect(block.rect);
        painter.rect_stroke(rect, 0.0, (5.0, Color32::BLACK), StrokeKind::Inside);
        painter.rect_stroke(
            rect.shrink(1.0),
            0.0,
            (3.0, Color32::WHITE),
            StrokeKind::Inside,
        );
    }
}

pub fn paint(
    painter: &Painter,
    screen: &Screen,
    tree: &Tree,
    blocks: &[Block],
    selection: &Selection,
    by: ColourBy,
) {
    let line = screen.pixels_per_point.round().max(1.0) / screen.pixels_per_point;
    for block in blocks {
        let node = block.content.node();
        let (colour, text) = match block.content {
            Content::Rest(rest) if rest.kind == RestKind::Free => (FREE, Color32::WHITE),
            Content::Rest(_) => (NOT_FOUND, Color32::WHITE),
            Content::TooSmall(largest) => (
                colour::of_several(tree, largest, block.depth, by),
                Color32::BLACK,
            ),
            Content::File(node) | Content::Folder(node) => {
                (colour::of(tree, node, block.depth, by), Color32::BLACK)
            }
        };
        let is_selected = node.is_some_and(|node| selection.contains(node));
        let rect = screen.rect(block.rect);
        // One line wider than the block, so neighbours share their outline.
        painter.rect_filled(
            Rect::from_min_max(rect.min, rect.max + vec2(line, line)),
            0.0,
            Color32::BLACK,
        );
        if is_selected {
            if selection.is_several() {
                // Or neighbours would look like one block.
                let inside = Rect::from_min_max(rect.min + vec2(line, line), rect.max);
                painter.rect_stroke(inside, 0.0, (line, Color32::GRAY), StrokeKind::Inside);
            }
            paint_label(painter, rect, tree, block, Color32::WHITE);
            continue;
        }
        let inside = Rect::from_min_max(rect.min + vec2(line, line), rect.max);
        if !inside.is_positive() {
            continue;
        }
        painter.rect_filled(inside, 0.0, colour.lerp_to_gamma(Color32::BLACK, 0.25));
        painter.rect_filled(
            Rect::from_min_max(inside.min, inside.max - vec2(line, line)),
            0.0,
            colour.lerp_to_gamma(Color32::WHITE, 0.6),
        );
        painter.rect_filled(inside.shrink(line), 0.0, colour);
        paint_label(painter, rect, tree, block, text);
    }
}

fn paint_label(painter: &Painter, rect: Rect, tree: &Tree, block: &Block, colour: Color32) {
    let (name, size) = match block.content {
        Content::File(node) | Content::Folder(node) => {
            (tree.name(node).to_string_lossy(), tree.size(node))
        }
        Content::Rest(rest) => (rest::name(rest.kind).into(), rest.size),
        Content::TooSmall(_) => return,
    };
    let painter = painter.with_clip_rect(rect.shrink(1.0).intersect(painter.clip_rect()));
    let galley = painter.layout_no_wrap(name.into_owned(), FONT, colour);
    let left = rect.left() + 3.0;
    if matches!(block.content, Content::Folder(_)) {
        painter.galley(pos2(left, rect.top() + 0.5), galley, colour);
        return;
    }
    let centred = left.max(rect.center().x - galley.size().x / 2.0);
    let height = galley.size().y;
    let shows_size = rect.width() >= ROOM_FOR_SIZE.0 && rect.height() >= ROOM_FOR_SIZE.1;
    let middle = rect.center().y - if shows_size { height } else { height / 2.0 };
    painter.galley(pos2(centred, middle), galley, colour);
    if shows_size {
        painter.text(
            pos2(rect.center().x, middle + height),
            Align2::CENTER_TOP,
            size::format(size),
            FONT,
            colour,
        );
    }
}
