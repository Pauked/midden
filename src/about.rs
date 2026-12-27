//! The About window: which midden this is, and every shortcut.

use eframe::egui::{
    ColorImage, Grid, Id, Modal, ScrollArea, TextureHandle, TextureOptions, Ui, vec2,
};

use crate::app_icon;
use crate::keys;

const ICON_SIZE: f32 = 72.0;

/// `true` once it should close.
pub fn draw(ui: &Ui) -> bool {
    let modal = Modal::new(Id::unique("about")).show(ui.ctx(), |ui| {
        let screen = ui.ctx().content_rect().size();
        ui.set_width(460.0_f32.min(screen.x - 40.0));
        ui.horizontal(|ui| {
            icon(ui);
            ui.vertical(|ui| {
                ui.heading("midden");
                ui.label(concat!("Version ", env!("CARGO_PKG_VERSION")));
                ui.label(concat!("Built ", env!("BUILD_DATE")));
            });
        });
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

/// Drawn the first time, for the sharpest screen there is, and kept.
fn icon(ui: &mut Ui) {
    const PIXELS: u32 = 2 * ICON_SIZE as u32;
    let id = Id::unique("app icon");
    let known: Option<TextureHandle> = ui.data(|data| data.get_temp(id));
    let texture = known.unwrap_or_else(|| {
        let size = [PIXELS as usize; 2];
        let image = ColorImage::from_rgba_unmultiplied(size, &app_icon::draw(PIXELS));
        let texture = ui
            .ctx()
            .load_texture("app icon", image, TextureOptions::LINEAR);
        ui.data_mut(|data| data.insert_temp(id, texture.clone()));
        texture
    });
    ui.image((texture.id(), vec2(ICON_SIZE, ICON_SIZE)));
}
