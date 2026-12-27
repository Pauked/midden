//! The About window: which midden this is, and every shortcut.

use eframe::egui::{Grid, Id, Modal, ScrollArea, Ui};

use crate::keys;

/// `true` once it should close.
pub fn draw(ui: &Ui) -> bool {
    let modal = Modal::new(Id::unique("about")).show(ui.ctx(), |ui| {
        let screen = ui.ctx().content_rect().size();
        ui.set_width(460.0_f32.min(screen.x - 40.0));
        ui.heading("midden");
        ui.label(concat!("Version ", env!("CARGO_PKG_VERSION")));
        ui.label(concat!("Built ", env!("BUILD_DATE")));
        ui.add_space(6.0);
        ui.label("See what is filling a disk, as one picture.");
        ui.label("Made by Paul Healey.");
        ui.weak("Inspired by SpaceMonger, by Sean Werkema.");
        ui.separator();
        ScrollArea::vertical()
            .max_height((screen.y - 260.0).max(80.0))
            .show(ui, |ui| {
                Grid::new("keys")
                    .num_columns(2)
                    .spacing([24.0, 6.0])
                    .show(ui, |ui| {
                        for (keys, does) in keys::help() {
                            ui.strong(keys);
                            ui.label(does);
                            ui.end_row();
                        }
                    });
            });
        ui.add_space(6.0);
        ui.button("Close").clicked()
    });
    modal.inner || modal.should_close()
}
