//! How a row of the list looks.

use eframe::egui::{
    Align2, Color32, FontId, Rect, Shape, TextStyle, TextWrapMode, Ui, WidgetText, pos2, vec2,
};

pub const ROW_HEIGHT: f32 = 20.0;
/// With a second line.
pub const TALL_ROW_HEIGHT: f32 = 36.0;
/// Room for the triangle that marks a folder.
const MARK_WIDTH: f32 = 16.0;

pub struct Text<'a> {
    pub name: &'a str,
    pub size: &'a str,
    /// A second line, smaller.
    pub below: Option<&'a str>,
    pub is_folder: bool,
}

/// What is behind the text: `bar` is a colour, and how much of the width it
/// takes up, from 0 to 1.
pub fn back(ui: &Ui, rect: Rect, is_marked: bool, is_hovered: bool, bar: (Color32, f32)) {
    let visuals = ui.visuals();
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if is_marked {
        painter.rect_filled(rect, 0.0, visuals.selection.bg_fill);
    } else if is_hovered {
        painter.rect_filled(rect, 0.0, visuals.widgets.hovered.weak_bg_fill);
    }
    let (colour, share) = bar;
    let bar = rect.shrink2(vec2(0.0, 2.0));
    painter.rect_filled(
        bar.with_max_x(bar.left() + bar.width() * share.min(1.0)),
        0.0,
        colour.gamma_multiply(0.35),
    );
}

pub fn text(ui: &Ui, rect: Rect, text: &Text<'_>, is_marked: bool) {
    let visuals = ui.visuals();
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let colour = if is_marked {
        visuals.strong_text_color()
    } else {
        visuals.text_color()
    };
    let middle = match text.below {
        Some(_) => rect.top() + ROW_HEIGHT / 2.0,
        None => rect.center().y,
    };
    if text.is_folder {
        let left = rect.left() + 5.0;
        let triangle = vec![
            pos2(left, middle - 4.0),
            pos2(left + 6.0, middle),
            pos2(left, middle + 4.0),
        ];
        painter.add(Shape::convex_polygon(triangle, colour, (0.0, colour)));
    }
    let font: FontId = TextStyle::Body.resolve(ui.style());
    let size = painter.text(
        pos2(rect.right() - 4.0, middle),
        Align2::RIGHT_CENTER,
        text.size,
        font,
        colour,
    );
    let left = rect.left() + MARK_WIDTH;
    let galley = WidgetText::from(text.name).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        size.left() - 8.0 - left,
        TextStyle::Body,
    );
    painter.galley(pos2(left, middle - galley.size().y / 2.0), galley, colour);
    if let Some(below) = text.below {
        let galley = WidgetText::from(below).into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            rect.right() - 4.0 - left,
            TextStyle::Small,
        );
        let colour = if is_marked {
            colour
        } else {
            visuals.weak_text_color()
        };
        painter.galley(pos2(left, middle + 8.0), galley, colour);
    }
}
