//! The buttons along the bottom of a window in front of the rest.

use eframe::egui::{Align, Layout, Ui};

/// Draws `others` at the left and Close at the right, away from anything that
/// can't be undone. Returns what `others` does, and whether Close was clicked.
///
/// It comes last, as it is as wide as what is above it.
pub fn draw<R>(ui: &mut Ui, others: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    let width = ui.min_rect().width();
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.set_width(width);
        let others = others(ui);
        let close = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.button("Close").clicked()
        });
        (others, close.inner)
    })
    .inner
}

/// Only Close, at the right.
pub fn close(ui: &mut Ui) -> bool {
    draw(ui, |_| ()).1
}
