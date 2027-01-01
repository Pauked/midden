//! The row of buttons across the top, in groups: where to look, how close, what
//! to show, favourites and, at the far end, midden itself.

use eframe::egui::{
    Align, Align2, FontSelection, Layout, Response, Sense, TextStyle, Ui, Widget, WidgetInfo,
    accesskit::Role, pos2, vec2,
};

use crate::icon::{self, Icon};
use crate::keys::{self, Command};
use crate::settings::Settings;
use crate::tree::Tree;
use crate::view::View;
use crate::window::Wish;

const PADDING: f32 = 7.0;
const GAP: f32 = 5.0;
const HEIGHT: f32 = 24.0;
/// How wide the window must be for the buttons to have words as well.
pub const ROOM_FOR_WORDS: f32 = 1010.0;

pub fn draw(
    ui: &mut Ui,
    tree: &Tree,
    view: &mut View,
    settings: &mut Settings,
    has_free_space: bool,
    is_finding: bool,
) -> Option<Wish> {
    let mut wish = None;
    let has_words = ui.available_width() >= ROOM_FOR_WORDS;
    let button = |icon, name, command| Button {
        icon,
        name,
        command,
        has_words,
        is_on: None,
        hint: None,
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if ui
            .add(button(Icon::Folder, "Open", Command::ShowDrives))
            .clicked()
        {
            wish = Some(Wish::OpenAnother);
        }
        if ui
            .add(button(
                Icon::IntoFolder,
                "Go to Folder",
                Command::GoToFolder,
            ))
            .clicked()
        {
            wish = Some(Wish::GoToFolder);
        }
        let find = button(Icon::Lens, "Find", Command::Find).on(is_finding);
        if ui.add(find).clicked() {
            wish = Some(Wish::Find);
        }
        ui.separator();

        let zoom_in = button(Icon::ZoomIn, "Zoom In", Command::OpenSelected);
        if ui.add_enabled(view.can_zoom_in(tree), zoom_in).clicked() {
            view.zoom_in(tree);
        }
        let zoom_out = button(Icon::ZoomOut, "Zoom Out", Command::Up);
        if ui.add_enabled(view.can_zoom_out(tree), zoom_out).clicked() {
            view.zoom_out(tree);
        }
        let zoom_full = button(Icon::ZoomFull, "Zoom Full", Command::Top);
        if ui.add_enabled(view.can_zoom_out(tree), zoom_full).clicked() {
            view.zoom_full(tree);
        }
        ui.separator();

        let list = button(Icon::List, "List", Command::ToggleList).on(settings.shows_list);
        if ui.add(list).clicked() {
            settings.shows_list = !settings.shows_list;
        }
        // Not lit in a folder, as none is on show there.
        let free_space = button(Icon::Pie, "Free Space", Command::ToggleWholeDisk)
            .on(settings.shows_whole_disk && has_free_space);
        let free_space = ui.add_enabled(has_free_space, free_space);
        let free_space = free_space.on_disabled_hover_text(NO_FREE_SPACE);
        if free_space.clicked() {
            settings.shows_whole_disk = !settings.shows_whole_disk;
        }
        ui.separator();

        let path = tree.path(view.folder());
        let is_favourite = settings.is_favourite(&path);
        let star = if is_favourite {
            Icon::FilledStar
        } else {
            Icon::Star
        };
        if ui
            .add(button(star, "Favourite", Command::ToggleFavourite).on(is_favourite))
            .clicked()
        {
            settings.toggle_favourite(&path);
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(button(Icon::Information, "About", Command::About))
                .clicked()
            {
                wish = Some(Wish::About);
            }
            if ui
                .add(button(Icon::Sliders, "Settings", Command::Settings))
                .clicked()
            {
                wish = Some(Wish::Settings);
            }
        });
    });
    wish
}

/// Why that button does nothing.
const NO_FREE_SPACE: &str = "Only shown at the top of a whole drive, with everything on the map";

pub struct Button {
    pub icon: Icon,
    pub name: &'static str,
    /// The shortcut that does the same.
    pub command: Command,
    pub has_words: bool,
    /// For one that stays pressed.
    pub is_on: Option<bool>,
    /// What to say when the pointer rests on it, if not its name.
    pub hint: Option<String>,
}

impl Button {
    fn on(self, is_on: bool) -> Self {
        Self {
            is_on: Some(is_on),
            ..self
        }
    }
}

impl Widget for Button {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontSelection::from(TextStyle::Button).resolve(ui.style());
        let words = self.has_words.then(|| {
            let colour = ui.visuals().text_color();
            ui.painter()
                .layout_no_wrap(self.name.to_owned(), font.clone(), colour)
        });
        let words_width = words.map_or(0.0, |words| words.size().x + GAP);
        let size = vec2(icon::SIZE + words_width + 2.0 * PADDING, HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| match self.is_on {
            Some(is_on) => WidgetInfo::selected(Role::Button, ui.is_enabled(), is_on, self.name),
            None => WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.name),
        });

        // The star shows that it is on by itself.
        let is_filled = self.is_on == Some(true) && self.icon != Icon::FilledStar;
        let look = ui.style().interact_selectable(&response, is_filled);
        if is_filled || response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(rect, look.corner_radius, look.weak_bg_fill);
        }
        let middle = rect.center().y;
        let icon = Align2::LEFT_CENTER.anchor_size(
            pos2(rect.left() + PADDING, middle),
            vec2(icon::SIZE, icon::SIZE),
        );
        self.icon.paint(ui.painter(), icon, look.text_color());
        if self.has_words {
            ui.painter().text(
                pos2(icon.right() + GAP, middle),
                Align2::LEFT_CENTER,
                self.name,
                font,
                look.text_color(),
            );
        }
        let hint = self.hint.unwrap_or_else(|| self.name.to_owned());
        let hint = match keys::first(self.command) {
            Some(keys) => format!("{hint} ({keys})"),
            None => hint,
        };
        response.on_hover_text(&hint).on_disabled_hover_text(&hint)
    }
}
