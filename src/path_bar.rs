//! What was scanned, and the path from there to the folder on show. Each part
//! is a way back up, and has the same menu as an item on the map.

use eframe::egui::{Align, Button, Layout, Response, RichText, ScrollArea, Ui};

use crate::item_menu;
use crate::size;
use crate::tree::{NodeId, Tree};
use crate::window::{News, Wish};

/// The same whatever is in it, so the map stays put.
const HEIGHT: f32 = 24.0;

/// What was done with a part of the path.
#[derive(Default)]
pub struct Picked {
    /// It was clicked.
    pub folder: Option<NodeId>,
    /// Something in its menu was.
    pub wish: Option<Wish>,
}

pub fn draw(ui: &mut Ui, tree: &Tree, folder: NodeId, news: &News) -> Picked {
    ui.allocate_ui_with_layout(
        [ui.available_width(), HEIGHT].into(),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.set_height(HEIGHT);
            ui.weak(&news.scanned);
            if let Some(space) = news.space {
                ui.add_space(8.0);
                ui.label(format!(
                    "{} free of {}",
                    size::format(space.free),
                    size::format(space.total)
                ));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts(ui, tree, folder, news)
            })
            .inner
        },
    )
    .inner
}

fn parts(ui: &mut Ui, tree: &Tree, folder: NodeId, news: &News) -> Picked {
    let root = tree.root();
    let heading = ui.add(Button::new(RichText::new(&news.name).heading().strong()).frame(false));
    let heading = heading.on_hover_text(tree.path(root).display().to_string());
    let mut picked = Picked::default();
    picked.note(&heading, tree, root, news);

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
            let text = RichText::new(name);
            let text = if node == folder { text.strong() } else { text };
            let part = ui.add(Button::new(text).frame(false));
            picked.note(&part, tree, node, news);
        }
        ui.label(format!("·  {}", size::format(tree.size(folder))));
    });
    picked
}

impl Picked {
    fn note(&mut self, part: &Response, tree: &Tree, node: NodeId, news: &News) {
        if part.clicked() {
            self.folder = Some(node);
        }
        if let Some(wish) = item_menu::show(part, tree, &[node], news.disk) {
            self.wish = Some(wish);
        }
    }
}
