//! The order of the list, and the headings that change it.

use std::cmp::Ordering;
use std::ffi::OsStr;

use eframe::egui::{Align2, Rect, Sense, Shape, TextStyle, Ui, WidgetInfo, accesskit::Role};
use eframe::egui::{Id, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::tree::{NodeId, Tree};

const HEIGHT: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    LargestFirst,
    SmallestFirst,
    /// From A to Z.
    Name,
    NameReversed,
}

impl Sort {
    #[must_use]
    pub fn by_name(self) -> Self {
        match self {
            Self::Name => Self::NameReversed,
            _ => Self::Name,
        }
    }

    #[must_use]
    pub fn by_size(self) -> Self {
        match self {
            Self::LargestFirst => Self::SmallestFirst,
            _ => Self::LargestFirst,
        }
    }

    pub fn sort(self, tree: &Tree, items: &mut [NodeId]) {
        let by_size = |a: NodeId, b: NodeId| tree.largest_first(a, b);
        let by_name = |a: NodeId, b: NodeId| {
            compare_names(tree.name(a), tree.name(b)).then_with(|| by_size(a, b))
        };
        match self {
            Self::LargestFirst => items.sort_by(|&a, &b| by_size(a, b)),
            Self::SmallestFirst => items.sort_by(|&a, &b| by_size(b, a)),
            Self::Name => items.sort_by(|&a, &b| by_name(a, b)),
            Self::NameReversed => items.sort_by(|&a, &b| by_name(b, a)),
        }
    }

    /// The headings. Clicking the one in use turns the order round.
    pub fn draw(&mut self, ui: &mut Ui) {
        let size = vec2(ui.available_width(), HEIGHT);
        let (row, _) = ui.allocate_exact_size(size, Sense::hover());
        let (name, size) = row.split_left_right_at_fraction(0.6);
        let is_up = |up, down| match *self {
            sort if sort == up => Some(true),
            sort if sort == down => Some(false),
            _ => None,
        };
        let name_up = is_up(Self::Name, Self::NameReversed);
        let size_up = is_up(Self::SmallestFirst, Self::LargestFirst);
        if heading(ui, name, "Name", name_up) {
            *self = self.by_name();
        } else if heading(ui, size, "Size", size_up) {
            *self = self.by_size();
        }
    }
}

/// Names on the left and sizes on the right, like what is under them. The
/// triangle points up when the least is first. `true` if clicked.
fn heading(ui: &Ui, rect: Rect, name: &str, is_up: Option<bool>) -> bool {
    let response = ui.interact(rect, Id::unique(("sort", name)), Sense::click());
    response.widget_info(|| {
        let label = format!("Sort by {}", name.to_lowercase());
        WidgetInfo::selected(Role::Button, true, is_up.is_some(), label)
    });
    let visuals = ui.visuals();
    let colour = match is_up {
        _ if response.hovered() || response.has_focus() => visuals.strong_text_color(),
        Some(_) => visuals.text_color(),
        None => visuals.weak_text_color(),
    };
    let font = TextStyle::Small.resolve(ui.style());
    let middle = rect.center().y;
    let is_left = name == "Name";
    let (at, align) = if is_left {
        (rect.left() + 16.0, Align2::LEFT_CENTER)
    } else {
        (rect.right() - 4.0, Align2::RIGHT_CENTER)
    };
    let text = ui
        .painter()
        .text(pos2(at, middle), align, name, font, colour);
    if let Some(is_up) = is_up {
        let x = if is_left {
            text.right() + 7.0
        } else {
            text.left() - 7.0
        };
        let tip = if is_up { -2.5 } else { 2.5 };
        let corners = [(-3.5, -tip), (3.5, -tip), (0.0, tip)];
        let corners = corners.map(|(across, down)| pos2(x + across, middle + down));
        let triangle = Shape::convex_polygon(corners.to_vec(), colour, (0.0, colour));
        ui.painter().add(triangle);
    }
    response.clicked()
}

/// As the Finder does: capitals make no difference, and a number counts as one,
/// so that 2 comes before 10.
#[must_use]
pub fn compare_names(a: &OsStr, b: &OsStr) -> Ordering {
    let (mut a, mut b) = (a.as_encoded_bytes(), b.as_encoded_bytes());
    loop {
        let (Some(first), Some(second)) = (a.first(), b.first()) else {
            return a.len().cmp(&b.len());
        };
        let order = if first.is_ascii_digit() && second.is_ascii_digit() {
            let (left, right) = (take_number(&mut a), take_number(&mut b));
            left.len().cmp(&right.len()).then_with(|| left.cmp(right))
        } else {
            let order = first.to_ascii_lowercase().cmp(&second.to_ascii_lowercase());
            (a, b) = (&a[1..], &b[1..]);
            order
        };
        if order.is_ne() {
            return order;
        }
    }
}

/// Its digits, without any zeros in front.
fn take_number<'a>(text: &mut &'a [u8]) -> &'a [u8] {
    let is_other = |byte: &u8| !byte.is_ascii_digit();
    let end = text.iter().position(is_other).unwrap_or(text.len());
    let (number, rest) = text.split_at(end);
    *text = rest;
    let zeros = number.iter().take_while(|&&byte| byte == b'0').count();
    &number[zeros..]
}

#[cfg(test)]
mod tests {
    use super::compare_names;
    use std::ffi::OsStr;

    #[test]
    fn names_go_as_in_the_finder() {
        let sorted = [
            "",
            "Apple",
            "apple pie",
            "Banana",
            "clip 2",
            "Clip 10",
            "clip 10b",
            "clip x",
            "zoo",
        ];
        for pair in sorted.windows(2) {
            let (a, b) = (OsStr::new(pair[0]), OsStr::new(pair[1]));
            assert!(compare_names(a, b).is_lt(), "{pair:?}");
            assert!(compare_names(b, a).is_gt(), "{pair:?}");
        }
        let same = compare_names("clip 007".as_ref(), "CLIP 7".as_ref());
        assert!(same.is_eq());
    }
}
