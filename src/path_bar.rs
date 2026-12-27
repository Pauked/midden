//! What was scanned, and the path from there to the folder on show. Each part
//! is a way back up.

use eframe::egui::{Align, Button, Layout, RichText, ScrollArea, Ui};

use crate::size;
use crate::tree::{NodeId, Tree};

/// The same whatever is in it, so the map stays put.
const HEIGHT: f32 = 24.0;

/// `name` is what was scanned and `scanned` is when. Returns the folder that was
/// clicked.
pub fn draw(ui: &mut Ui, tree: &Tree, folder: NodeId, name: &str, scanned: &str) -> Option<NodeId> {
    ui.allocate_ui_with_layout(
        [ui.available_width(), HEIGHT].into(),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.set_height(HEIGHT);
            ui.weak(scanned);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts(ui, tree, folder, name)
            })
            .inner
        },
    )
    .inner
}

fn parts(ui: &mut Ui, tree: &Tree, folder: NodeId, name: &str) -> Option<NodeId> {
    let root = tree.root();
    let heading = ui.add(Button::new(RichText::new(name).heading().strong()).frame(false));
    let heading = heading.on_hover_text(tree.path(root).display().to_string());
    let mut clicked = heading.clicked().then_some(root);

    let mut below: Vec<NodeId> = std::iter::successors(Some(folder), |&node| tree.parent(node))
        .filter(|&node| node != root)
        .collect();
    below.reverse();
    // A path too long for the window keeps its end in sight.
    let path = ScrollArea::horizontal().stick_to_right(true);
    path.show(ui, |ui| {
        for node in below {
            ui.weak("›");
            let name = tree.name(node).to_string_lossy();
            if node == folder {
                ui.strong(name);
            } else if ui.add(Button::new(name).frame(false)).clicked() {
                clicked = Some(node);
            }
        }
        ui.label(format!("·  {}", size::format(tree.size(folder))));
    });
    clicked
}
