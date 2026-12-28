//! The window with every keyboard shortcut.

use eframe::egui::{Grid, Id, Modal, ScrollArea, Ui};

use crate::keys::{self, Group};
use crate::words;

/// Narrower than this, everything is in one column.
const ROOM_FOR_TWO: f32 = 900.0;

/// `true` once it should close.
pub fn draw(ui: &Ui) -> bool {
    let modal = Modal::new(Id::unique("shortcuts")).show(ui.ctx(), |ui| {
        let screen = ui.ctx().content_rect().size();
        let has_room = screen.x >= ROOM_FOR_TWO;
        ui.heading("Keyboard Shortcuts");
        let height = (screen.y - 130.0).max(80.0);
        ScrollArea::vertical()
            .max_height(height)
            // Or it grows to its size a little with every frame.
            .min_scrolled_height(height)
            .show(ui, |ui| {
                if has_room {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| table(ui, Group::GettingAround));
                        ui.add_space(28.0);
                        ui.vertical(|ui| {
                            table(ui, Group::Files);
                            table(ui, Group::Window);
                        });
                    });
                } else {
                    for group in Group::ALL {
                        table(ui, group);
                    }
                }
            });
        ui.add_space(6.0);
        ui.button("Close").clicked()
    });
    modal.inner || modal.should_close()
}

fn table(ui: &mut Ui, group: Group) {
    ui.add_space(8.0);
    ui.strong(group.name());
    ui.add_space(4.0);
    Grid::new(group.name())
        .num_columns(2)
        .spacing([20.0, 6.0])
        .show(ui, |ui| {
            for (keys, does) in keys::help(group) {
                ui.label(keys);
                ui.weak(words::localised(does));
                ui.end_row();
            }
        });
}
