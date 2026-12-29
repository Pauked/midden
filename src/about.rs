//! The About window: which midden this is, and who made it.

use eframe::egui::{ColorImage, Id, Modal, TextureHandle, TextureOptions, Ui, vec2};

use crate::app_icon;

const ICON_SIZE: f32 = 72.0;
/// Where to read about midden and who made it, and where its code is.
const PAGES: [&str; 2] = [
    "https://paulhealey.io/projects/midden/",
    "https://github.com/Pauked/midden",
];

pub enum Choice {
    Close,
    /// In place of this window.
    Help,
    /// Opens a web page, and leaves this window as it is.
    Visit(&'static str),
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
        let visits = PAGES
            .into_iter()
            .filter(|page| ui.link(address(page)).clicked());
        let visit = visits.last().map(Choice::Visit);
        ui.add_space(6.0);
        ui.weak("Inspired by SpaceMonger v1, by Sean Werkema.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let closes = ui.button("Close").clicked();
            let helps = ui.button("Help").clicked();
            let help = helps.then_some(Choice::Help);
            visit.or(help).or(closes.then_some(Choice::Close))
        })
        .inner
    });
    let closes = modal.should_close().then_some(Choice::Close);
    modal.inner.or(closes)
}

/// A page as people write it.
fn address(page: &str) -> &str {
    page.trim_start_matches("https://").trim_end_matches('/')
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
