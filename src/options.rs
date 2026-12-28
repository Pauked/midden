//! The settings window.

use eframe::egui::{Checkbox, Id, Modal, Ui};

use crate::colour::ColourBy;
use crate::settings::{Appearance, Settings};
use crate::size;

/// What was picked that is not a setting.
#[derive(Debug, PartialEq, Eq)]
pub enum Picked {
    ClearScans,
    Close,
}

/// `scans` is how many are saved, and their size.
pub fn draw(ui: &Ui, settings: &mut Settings, scans: (usize, u64)) -> Option<Picked> {
    let modal = Modal::new(Id::unique("settings")).show(ui.ctx(), |ui| {
        ui.set_width(360.0_f32.min(ui.ctx().content_rect().width() - 40.0));
        ui.heading("Settings");
        ui.add_space(6.0);
        ui.strong("Appearance");
        ui.horizontal(|ui| {
            for appearance in Appearance::ALL {
                ui.radio_value(&mut settings.appearance, appearance, appearance.name());
            }
        });
        ui.add_space(6.0);
        ui.strong("Colour the map by");
        ui.horizontal(|ui| {
            for by in ColourBy::ALL {
                ui.radio_value(&mut settings.colour_by, by, by.name());
            }
        });
        ui.add_space(6.0);
        ui.strong("Show");
        ui.checkbox(&mut settings.shows_list, "The list beside the map");
        ui.checkbox(
            &mut settings.shows_whole_disk,
            "Free space, on a whole drive",
        );
        ui.checkbox(&mut settings.shows_details, "Details at the pointer");
        ui.add_enabled(
            settings.shows_list,
            Checkbox::new(
                &mut settings.shows_details_in_list,
                "Details above the list",
            ),
        );
        ui.add_space(6.0);
        ui.strong("Saved scans");
        let (count, bytes) = scans;
        let clear = ui.horizontal(|ui| {
            ui.label(match count {
                0 => "None".to_owned(),
                _ => format!("{count}, taking up {}", size::format(bytes)),
            });
            let button = ui.add_enabled_ui(count > 0, |ui| ui.button("Clear Saved Scans"));
            button.inner.clicked()
        });
        ui.add_space(6.0);
        let close = ui.button("Close").clicked();
        if clear.inner {
            Some(Picked::ClearScans)
        } else {
            close.then_some(Picked::Close)
        }
    });
    let closes = modal.should_close();
    modal.inner.or(closes.then_some(Picked::Close))
}
