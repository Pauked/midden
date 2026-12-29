//! The first screen: somewhere to type, the drives, and the favourites.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{
    Align2, CentralPanel, EventFilter, Key, Modifiers, Response, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextStyle, Ui, UiBuilder, WidgetInfo, accesskit::Role, pos2, vec2,
};

use crate::disk::Drive;
use crate::goto::{GoTo, Known, shorten};
use crate::icon::{self, Icon};
use crate::settings::Settings;
use crate::size;
use crate::system::volumes::is_connected;

const WIDTH: f32 = 560.0;

/// What was picked on the start screen.
pub enum Choice {
    Open(PathBuf),
    ChooseFolder,
    Back,
    ScanHistory,
    About,
    Shortcuts,
    Help,
}

pub struct Start<'a> {
    pub drives: &'a [Drive],
    pub known: Known<'a>,
    pub problem: Option<&'a str>,
    /// When each place was last scanned, for reading.
    pub scanned: &'a HashMap<PathBuf, String>,
}

impl Start<'_> {
    pub fn draw(&self, ui: &mut Ui, go_to: &mut GoTo, settings: &mut Settings) -> Option<Choice> {
        CentralPanel::default()
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let room = ui.available_rect_before_wrap();
                        let width = (room.width() - 32.0).min(WIDTH);
                        let column = room.with_min_x(room.center().x - width / 2.0);
                        let column = column.with_max_x(column.left() + width);
                        let column = UiBuilder::new().max_rect(column);
                        ui.scope_builder(column, |ui| self.column(ui, go_to, settings))
                            .inner
                    })
                    .inner
            })
            .inner
    }

    fn column(&self, ui: &mut Ui, go_to: &mut GoTo, settings: &mut Settings) -> Option<Choice> {
        ui.add_space(24.0);
        ui.heading("What is filling your disk?");
        ui.add_space(8.0);
        if let Some(problem) = self.problem {
            ui.colored_label(ui.visuals().error_fg_color, problem);
        }
        let mut choice = go_to.draw(ui, &self.known).map(Choice::Open);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let button = |ui: &mut Ui, label| {
                let button = ui.button(label);
                outlined(ui, button).clicked()
            };
            if button(ui, "Choose Folder…") {
                choice = Some(Choice::ChooseFolder);
            }
            if self.known.scan.is_some() && button(ui, "Back to Map") {
                choice = Some(Choice::Back);
            }
            if button(ui, "Scan History") {
                choice = Some(Choice::ScanHistory);
            }
            if button(ui, "About") {
                choice = Some(Choice::About);
            }
            if button(ui, "Shortcuts") {
                choice = Some(Choice::Shortcuts);
            }
            if button(ui, "Help") {
                choice = Some(Choice::Help);
            }
        });

        // What the arrows move between.
        let mut rows = Vec::new();
        title(ui, "Drives");
        for drive in self.drives {
            let row = draw_drive(ui, drive, self.scanned(&drive.path));
            let row = outlined(ui, row);
            if row.clicked() {
                choice = Some(Choice::Open(drive.path.clone()));
            }
            rows.push(row);
        }

        title(ui, "Favourites");
        if settings.favourites.is_empty() {
            ui.weak("Open a folder and press Favourite to keep it here.");
        }
        let mut removed = None;
        for path in &settings.favourites {
            ui.horizontal(|ui| {
                let label = shorten(path, self.known.home);
                let is_there = is_connected(path, self.drives);
                let (star, _) =
                    ui.allocate_exact_size(vec2(icon::SIZE, icon::SIZE), Sense::hover());
                Icon::FilledStar.paint(ui.painter(), star, ui.visuals().text_color());
                let open = ui.add_enabled(is_there, eframe::egui::Button::new(label));
                let open = open.on_disabled_hover_text("Its drive isn't connected");
                let open = outlined(ui, open);
                if open.clicked() {
                    choice = Some(Choice::Open(path.clone()));
                }
                if is_there {
                    rows.push(open);
                }
                let remove = ui.small_button("Remove");
                if outlined(ui, remove).clicked() {
                    removed = Some(path.clone());
                }
                ui.weak(self.scanned(path));
            });
        }
        if let Some(path) = removed {
            settings.toggle_favourite(&path);
        }
        move_with_arrows(ui, &rows, go_to);
        choice
    }

    fn scanned(&self, path: &Path) -> &str {
        self.scanned.get(path).map_or("", String::as_str)
    }
}

/// Draws a line round a button that Return would press.
fn outlined(ui: &Ui, button: Response) -> Response {
    if button.has_focus() {
        let stroke = Stroke::new(2.0, ui.visuals().strong_text_color());
        ui.painter()
            .rect_stroke(button.rect, 4.0, stroke, StrokeKind::Outside);
    }
    button
}

/// Up and Down go through the drives and favourites, and between them and an
/// empty box.
fn move_with_arrows(ui: &Ui, rows: &[Response], go_to: &mut GoTo) {
    let on = rows.iter().position(Response::has_focus);
    if on.is_none() && !go_to.is_idle(ui) {
        return;
    }
    if let Some(row) = on.and_then(|index| rows.get(index)) {
        // Or egui would move as well, to whatever is nearest.
        let arrows = EventFilter {
            vertical_arrows: true,
            ..EventFilter::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(row.id, arrows));
    }
    let pressed = |key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
    let next = match (on, pressed(Key::ArrowUp), pressed(Key::ArrowDown)) {
        (None, _, true) => Some(0),
        (Some(index), _, true) => Some(index + 1),
        (Some(0), true, _) => return go_to.take_focus(),
        (Some(index), true, _) => Some(index - 1),
        _ => None,
    };
    if let Some(row) = next.and_then(|index| rows.get(index)) {
        row.request_focus();
        row.scroll_to_me(None);
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.add_space(20.0);
    ui.label(RichText::new(text).strong());
    ui.add_space(4.0);
}

/// The drive's name and free space, over a bar of how full it is.
fn draw_drive(ui: &mut Ui, drive: &Drive, scanned: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let room = format!(
        "{} free of {}",
        size::format(drive.free),
        size::format(drive.total)
    );
    response
        .widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}, {room}", drive.name)));
    let look = ui.style().interact(&response);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, look.weak_bg_fill);
    let font = TextStyle::Body.resolve(ui.style());
    let line = rect.top() + 13.0;
    let (left, right) = (rect.left() + 10.0, rect.right() - 10.0);
    let colour = look.text_color();
    let name = painter.text(
        pos2(left, line),
        Align2::LEFT_CENTER,
        &drive.name,
        font.clone(),
        colour,
    );
    painter.text(
        pos2(name.right() + 10.0, line),
        Align2::LEFT_CENTER,
        scanned,
        font.clone(),
        ui.visuals().weak_text_color(),
    );
    painter.text(pos2(right, line), Align2::RIGHT_CENTER, room, font, colour);

    let bar = rect.shrink2(vec2(10.0, 0.0));
    let bar = bar
        .with_min_y(rect.bottom() - 13.0)
        .with_max_y(rect.bottom() - 6.0);
    let used = drive.total.saturating_sub(drive.free) as f32 / drive.total.max(1) as f32;
    painter.rect_filled(bar, 2.0, ui.visuals().extreme_bg_color);
    painter.rect_filled(
        bar.with_max_x(bar.left() + bar.width() * used),
        2.0,
        ui.visuals().selection.bg_fill,
    );
    response
}

/// Drives and favourites, for the Go to Folder box to search.
pub fn places(drives: &[Drive], favourites: &[PathBuf]) -> Vec<PathBuf> {
    let connected = |path: &&PathBuf| is_connected(Path::new(path), drives);
    let favourites = favourites.iter().filter(connected).cloned();
    favourites
        .chain(drives.iter().map(|drive| drive.path.clone()))
        .collect()
}
