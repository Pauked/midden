//! The strip across the window: how a scan is going, or that the map is from a
//! saved one.

use eframe::egui::{
    Align, Button, Color32, CornerRadius, Frame, Label, Layout, Panel, RichText, Sense,
};
use eframe::egui::{Spinner, Ui, UiBuilder, vec2};

/// Amber, for something to do something about.
pub const OLD: Color32 = Color32::from_rgb(255, 191, 71);
/// Blue, for something being done about it.
pub const WORKING: Color32 = Color32::from_rgb(0, 82, 146);
/// As much of the blue as is done.
pub const DONE: Color32 = Color32::from_rgb(0, 112, 188);
const HEIGHT: f32 = 24.0;

pub enum Banner {
    /// When the scan on show was made.
    Old(String),
    Working(Working),
}

/// A scan on its way, or a saved one being opened.
pub struct Working {
    /// What is being done, and how far it has got.
    pub text: String,
    /// How much is done, from 0 to 1, if that is known.
    pub done: Option<f32>,
    pub can_stop: bool,
}

/// What was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clicked {
    Refresh,
    Stop,
}

impl Banner {
    pub fn draw(&self, ui: &mut Ui) -> Option<Clicked> {
        let strip = Panel::top("banner").frame(Frame::NONE);
        let fill = |ui: &mut Ui| match self {
            Self::Old(date) => old(ui, date),
            Self::Working(working) => working.fill(ui),
        };
        strip.show(ui, fill).inner
    }
}

fn old(ui: &mut Ui, date: &str) -> Option<Clicked> {
    let text = format!("Showing a saved scan from {date}. Click to refresh.");
    let button = Button::new(RichText::new(text).color(Color32::BLACK))
        .fill(OLD)
        .corner_radius(CornerRadius::ZERO)
        .min_size(vec2(ui.available_width(), HEIGHT));
    ui.add(button).clicked().then_some(Clicked::Refresh)
}

impl Working {
    fn fill(&self, ui: &mut Ui) -> Option<Clicked> {
        let size = vec2(ui.available_width(), HEIGHT);
        let (strip, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(strip, 0.0, WORKING);
        if let Some(done) = self.done {
            let done = strip.with_max_x(strip.left() + strip.width() * done.clamp(0.0, 1.0));
            ui.painter().rect_filled(done, 0.0, DONE);
        }
        // Where the text of the button was, so that only the colour jumps.
        let inside = strip.shrink2(vec2(ui.spacing().button_padding.x, 0.0));
        let from_right = Layout::right_to_left(Align::Center);
        let inside = UiBuilder::new().max_rect(inside).layout(from_right);
        ui.scope_builder(inside, |ui| {
            // At the end, so that it keeps still while the text changes.
            let stops = self.can_stop && ui.small_button("Stop").clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Spinner::new().size(14.0).color(Color32::WHITE));
                let text = RichText::new(&self.text).color(Color32::WHITE);
                ui.add(Label::new(text).truncate());
            });
            stops.then_some(Clicked::Stop)
        })
        .inner
    }
}
