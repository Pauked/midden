//! What went wrong, in a strip across the top that can't be missed.

use std::path::{Path, PathBuf};

use eframe::egui::{
    Align, Button, Color32, Frame, Label, Layout, Margin, Panel, RichText, Ui, UiBuilder,
};

pub const COLOUR: Color32 = Color32::from_rgb(0xa8, 0x24, 0x1c);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub text: String,
    /// A folder to scan again, which would put the map right.
    pub again: Option<Again>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Again {
    pub folder: PathBuf,
    pub name: String,
}

impl From<String> for Problem {
    fn from(text: String) -> Self {
        Self { text, again: None }
    }
}

/// What was clicked.
pub enum Clicked {
    Close,
    Scan(PathBuf),
}

impl Problem {
    pub fn draw(&self, ui: &mut Ui, can_scan: bool) -> Option<Clicked> {
        let frame = Frame::new()
            .fill(COLOUR)
            .inner_margin(Margin::symmetric(8, 4));
        let strip = Panel::top("problem").frame(frame);
        let fill = |ui: &mut Ui| {
            // The buttons first, so that a long message goes round them.
            let from_right = Layout::right_to_left(Align::TOP);
            ui.with_layout(from_right, |ui| {
                let mut clicked = None;
                if ui.button("Dismiss").clicked() {
                    clicked = Some(Clicked::Close);
                }
                if let Some(Again { folder, name }) = &self.again {
                    let scan = Button::new(format!("Scan {name} Again"));
                    if ui.add_enabled(can_scan, scan).clicked() {
                        clicked = Some(Clicked::Scan(folder.clone()));
                    }
                }
                let room = UiBuilder::new().layout(Layout::top_down(Align::LEFT));
                ui.scope_builder(room, |ui| {
                    let text = RichText::new(&self.text).color(Color32::WHITE);
                    ui.add(Label::new(text).wrap());
                });
                clicked
            })
            .inner
        };
        strip.show(ui, fill).inner
    }
}

/// The last part of a path, or all of one without.
#[must_use]
pub fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}
