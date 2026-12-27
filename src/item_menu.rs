//! What can be done with a file or folder, from a click with two fingers.

use std::path::PathBuf;

use eframe::egui::Response;

use crate::window::Wish;

pub fn show(response: &Response, path: impl Fn() -> PathBuf) -> Option<Wish> {
    let mut wish = None;
    response.context_menu(|ui| {
        if ui.button("Reveal in Finder").clicked() {
            wish = Some(Wish::Reveal(path()));
            ui.close();
        }
        if ui.button("Copy Path").clicked() {
            ui.ctx().copy_text(path().display().to_string());
            ui.close();
        }
        ui.separator();
        if ui.button("Move to Trash…").clicked() {
            wish = Some(Wish::AskToTrash(path()));
            ui.close();
        }
    });
    wish
}
