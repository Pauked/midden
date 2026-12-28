//! The About window: which midden this is, and who made it.

use eframe::egui::{ColorImage, Id, Modal, TextureHandle, TextureOptions, Ui, vec2};

use crate::app_icon;

const ICON_SIZE: f32 = 72.0;

pub enum Choice {
    Close,
    /// In place of this window.
    Help,
}

pub fn draw(ui: &Ui) -> Option<Choice> {
    let modal = Modal::new(Id::unique("about")).show(ui.ctx(), |ui| {
        ui.set_width(360.0_f32.min(ui.ctx().content_rect().width() - 40.0));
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
        ui.weak("Inspired by SpaceMonger v1, by Sean Werkema.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let closes = ui.button("Close").clicked();
            let helps = ui.button("Help").clicked();
            let help = helps.then_some(Choice::Help);
            help.or(closes.then_some(Choice::Close))
        })
        .inner
    });
    let closes = modal.should_close().then_some(Choice::Close);
    modal.inner.or(closes)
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
