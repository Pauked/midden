//! The strip across the window when the map is from a saved scan.

use eframe::egui::{Align, Button, Color32, CornerRadius, Frame, Layout, Panel, RichText, Sense};
use eframe::egui::{Spinner, Ui, UiBuilder, vec2};

/// Amber, for something to do something about.
pub const OLD: Color32 = Color32::from_rgb(255, 191, 71);
/// Blue, for something being done about it.
pub const REFRESHING: Color32 = Color32::from_rgb(0, 92, 160);
const HEIGHT: f32 = 24.0;

pub enum Banner {
    /// When the scan on show was made.
    Old(String),
    /// The same, while a new one is on its way.
    Refreshing(String),
}

impl Banner {
    /// `true` when it is clicked, to refresh.
    pub fn draw(&self, ui: &mut Ui) -> bool {
        let strip = Panel::top("banner").frame(Frame::NONE);
        strip.show(ui, |ui| self.fill(ui)).inner
    }

    fn fill(&self, ui: &mut Ui) -> bool {
        let size = vec2(ui.available_width(), HEIGHT);
        match self {
            Self::Old(date) => {
                let text = format!("Showing a saved scan from {date}. Click to refresh.");
                let button = Button::new(RichText::new(text).color(Color32::BLACK))
                    .fill(OLD)
                    .corner_radius(CornerRadius::ZERO)
                    .min_size(size);
                ui.add(button).clicked()
            }
            Self::Refreshing(date) => {
                let text = format!("Refreshing… Still showing the scan from {date}");
                let (strip, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(strip, 0.0, REFRESHING);
                // Where the text of the button was, so that only the colour jumps.
                let inside = strip.shrink2(vec2(ui.spacing().button_padding.x, 0.0));
                let row = Layout::left_to_right(Align::Center);
                ui.scope_builder(UiBuilder::new().max_rect(inside).layout(row), |ui| {
                    ui.label(RichText::new(text).color(Color32::WHITE));
                    ui.add(Spinner::new().size(14.0).color(Color32::WHITE));
                });
                false
            }
        }
    }
}
