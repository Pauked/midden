//! The Scan History window: every scan, and how the size of a drive or folder
//! has gone up and down.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui::{
    Align, Align2, ComboBox, Id, Label, Layout, Modal, RectAlign, RichText, ScrollArea, Sense,
    Shape, Stroke, TextStyle, Tooltip, Ui, Vec2, pos2, remap, vec2,
};

use crate::bottom_row;
use crate::date;
use crate::records::{Record, since_last};
use crate::size;

const WIDTH: f32 = 960.0;
const ROW: f32 = 20.0;
const CHART: f32 = 110.0;
/// Fewer than this don't make much of a line.
const ENOUGH_FOR_CHART: usize = 3;

#[derive(Debug, PartialEq, Eq)]
pub enum Picked {
    Clear,
    Close,
}

/// The records as they were when the window opened.
pub struct RecordsWindow {
    records: Vec<Record>,
    problem: Option<String>,
    /// Every folder with a record, and what to call it.
    places: Vec<(PathBuf, String)>,
    /// The only one to show. `None` for them all.
    place: Option<PathBuf>,
}

struct Column {
    name: &'static str,
    width: f32,
    is_number: bool,
}

const fn words(name: &'static str, width: f32) -> Column {
    Column {
        name,
        width,
        is_number: false,
    }
}

const fn number(name: &'static str, width: f32) -> Column {
    Column {
        name,
        width,
        is_number: true,
    }
}

const COLUMNS: [Column; 10] = [
    words("Finished", 150.0),
    words("Scanned", 130.0),
    number("Took", 88.0),
    number("Files", 86.0),
    number("A second", 72.0),
    number("Size", 72.0),
    number("Change", 82.0),
    number("Free", 72.0),
    number("Unread", 56.0),
    number("Version", 56.0),
];

impl RecordsWindow {
    /// Starts with only the records of `place`, if it has any.
    pub fn new(
        records: Result<Vec<Record>, String>,
        name: impl Fn(&Path) -> String,
        place: Option<&Path>,
    ) -> Self {
        let (records, problem) = match records {
            Ok(records) => (records, None),
            Err(problem) => (Vec::new(), Some(problem)),
        };
        let mut places: Vec<(PathBuf, String)> = Vec::new();
        for record in records.iter().rev() {
            if !places.iter().any(|(path, _)| *path == record.root) {
                places.push((record.root.clone(), name(&record.root)));
            }
        }
        let place = place.filter(|&place| places.iter().any(|(path, _)| path == place));
        Self {
            place: place.map(Path::to_owned),
            records,
            problem,
            places,
        }
    }

    /// The folder that the window is about, if only one.
    pub fn place(&self) -> Option<&Path> {
        self.place.as_deref()
    }

    pub fn draw(&mut self, ui: &Ui, now: SystemTime) -> Option<Picked> {
        let modal = Modal::new(Id::unique("scan history")).show(ui.ctx(), |ui| {
            let screen = ui.ctx().content_rect().size();
            ui.set_width(WIDTH.min(screen.x - 60.0));
            ui.heading("Scan History");
            ui.add_space(6.0);
            if let Some(problem) = &self.problem {
                ui.colored_label(ui.visuals().error_fg_color, problem);
            } else if self.records.is_empty() {
                ui.weak("Every scan from now on is listed here.");
            } else {
                self.pick_place(ui);
                self.chart(ui, now);
                ui.add_space(6.0);
                self.table(ui, (screen.y - 290.0).max(80.0), now);
            }
            let can_clear = !self.records.is_empty();
            let (clears, closes) = bottom_row::draw(ui, |ui| {
                let clear = ui.add_enabled_ui(can_clear, |ui| ui.button("Clear History"));
                clear.inner.clicked()
            });
            match clears {
                true => Some(Picked::Clear),
                false => closes.then_some(Picked::Close),
            }
        });
        let closes = modal.should_close();
        modal.inner.or(closes.then_some(Picked::Close))
    }

    fn name(&self, path: &Path) -> &str {
        let place = self.places.iter().find(|(place, _)| place == path);
        place.map_or("", |(_, name)| name)
    }

    fn pick_place(&mut self, ui: &mut Ui) {
        const ALL: &str = "Every drive and folder";
        let shown = self.place.as_deref().map_or(ALL, |path| self.name(path));
        ComboBox::from_id_salt("place")
            .width(220.0)
            .selected_text(shown.to_owned())
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.place, None, ALL);
                for (path, name) in &self.places {
                    ui.selectable_value(&mut self.place, Some(path.clone()), name)
                        .on_hover_text(path.display().to_string());
                }
            });
    }

    /// Where the records to show are, the newest first.
    fn shown(&self) -> Vec<usize> {
        let is_shown = |record: &Record| {
            self.place
                .as_ref()
                .is_none_or(|place| *place == record.root)
        };
        let records = self.records.iter().enumerate().rev();
        records
            .filter(|(_, record)| is_shown(record))
            .map(|(index, _)| index)
            .collect()
    }

    fn table(&self, ui: &mut Ui, height: f32, now: SystemTime) {
        let shown = self.shown();
        ScrollArea::horizontal().show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    for column in &COLUMNS {
                        cell(ui, column, RichText::new(column.name).strong());
                    }
                });
                ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(height)
                    .show_rows(ui, ROW, shown.len(), |ui, rows| {
                        for &index in &shown[rows] {
                            self.row(ui, index, now);
                        }
                    });
            });
        });
    }

    fn row(&self, ui: &mut Ui, index: usize, now: SystemTime) {
        let record = &self.records[index];
        let change = since_last(&self.records, index);
        let or_stopped = |text: String| match record.is_stopped {
            true => String::new(),
            false => text,
        };
        let speed = record
            .files_a_second()
            .map_or_else(String::new, size::count);
        let free = record.space.map(|space| size::format(space.free));
        let texts = [
            date::from_seconds(record.time, now),
            self.name(&record.root).to_owned(),
            duration(record.seconds),
            size::count(record.files),
            speed,
            match record.is_stopped {
                true => "Stopped".to_owned(),
                false => size::format(record.bytes),
            },
            change.map_or_else(String::new, |change| size::change(change.bytes)),
            free.unwrap_or_default(),
            or_stopped(size::count(record.unreadable)),
            record.version.clone(),
        ];
        let row = ui.horizontal(|ui| {
            for (column, text) in COLUMNS.iter().zip(texts) {
                let text = RichText::new(text);
                let text = if record.is_stopped { text.weak() } else { text };
                cell(ui, column, text);
            }
        });
        // Above, as below the last row it would cover the buttons.
        let mut tooltip = Tooltip::for_enabled(&row.response);
        tooltip.popup = tooltip.popup.align(RectAlign::TOP_START);
        tooltip.show(|ui| {
            ui.label(record.root.display().to_string());
            if let Some(change) = change {
                let files = match change.files {
                    0 => "as many files".to_owned(),
                    fewer @ ..0 => format!("{} fewer files", size::count(fewer.unsigned_abs())),
                    more => format!("{} more files", size::count(more.unsigned_abs())),
                };
                ui.label(format!("{files} than the last scan"));
            }
        });
    }

    /// The size at each scan of the one folder on show.
    fn chart(&self, ui: &mut Ui, now: SystemTime) {
        if self.place.is_none() {
            return;
        }
        let shown = self.shown().into_iter().rev();
        let scans: Vec<&Record> = shown
            .map(|index| &self.records[index])
            .filter(|record| !record.is_stopped)
            .collect();
        let ([first, .., last], true) = (scans.as_slice(), scans.len() >= ENOUGH_FOR_CHART) else {
            return;
        };
        let size = vec2(ui.available_width(), CHART);
        let (area, response) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 4.0, ui.visuals().extreme_bg_color);

        let sizes = scans.iter().map(|record| record.bytes);
        let least = sizes.clone().min().unwrap_or(0);
        let most = sizes.max().unwrap_or(0);
        let line = area.shrink2(vec2(12.0, 26.0));
        let place = |record: &Record| {
            let across = share(first.time, last.time, record.time);
            let up = share(least, most, record.bytes);
            pos2(
                remap(across, 0.0..=1.0, line.left()..=line.right()),
                remap(up, 0.0..=1.0, line.bottom()..=line.top()),
            )
        };
        let colour = ui.visuals().selection.bg_fill;
        let points: Vec<_> = scans.iter().map(|record| place(record)).collect();
        painter.add(Shape::line(points.clone(), Stroke::new(2.0, colour)));
        for &point in &points {
            painter.circle_filled(point, 3.0, colour);
        }

        let font = TextStyle::Small.resolve(ui.style());
        let weak = ui.visuals().weak_text_color();
        let corner = area.shrink(6.0);
        let write = |at, align, text| painter.text(at, align, text, font.clone(), weak);
        let most = format!("Most {}", size::format(most));
        write(corner.left_top(), Align2::LEFT_TOP, most);
        let least = format!("Least {}", size::format(least));
        write(corner.right_top(), Align2::RIGHT_TOP, least);
        let date = |record: &Record| date::from_seconds(record.time, now);
        write(corner.left_bottom(), Align2::LEFT_BOTTOM, date(first));
        write(corner.right_bottom(), Align2::RIGHT_BOTTOM, date(last));

        let Some(pointer) = response.hover_pos() else {
            return;
        };
        let distance = |point: &Vec2| (point.x - pointer.x).abs();
        let nearest = points
            .iter()
            .zip(&scans)
            .min_by(|(a, _), (b, _)| distance(&a.to_vec2()).total_cmp(&distance(&b.to_vec2())));
        if let Some((&point, record)) = nearest {
            painter.circle_stroke(
                point,
                6.0,
                Stroke::new(1.5, ui.visuals().strong_text_color()),
            );
            response.on_hover_text_at_pointer(format!(
                "{}, {}",
                size::format(record.bytes),
                date(record)
            ));
        }
    }
}

/// How far `at` is from `from` to `to`, or half way if those are the same.
fn share(from: u64, to: u64, at: u64) -> f32 {
    match to.saturating_sub(from) {
        0 => 0.5,
        length => (at.saturating_sub(from) as f64 / length as f64) as f32,
    }
}

fn cell(ui: &mut Ui, column: &Column, text: RichText) {
    let layout = match column.is_number {
        true => Layout::right_to_left(Align::Center),
        false => Layout::left_to_right(Align::Center),
    };
    ui.allocate_ui_with_layout(vec2(column.width, ROW), layout, |ui| {
        ui.set_min_size(vec2(column.width, ROW));
        ui.add(Label::new(text).truncate().selectable(false));
    });
}

/// `0.2 s`, `25.6 s`, `6 min 5 s`, `1 h 2 min`.
pub fn duration(seconds: f64) -> String {
    if seconds < 59.95 {
        return format!("{seconds:.1} s");
    }
    let seconds = seconds.round() as u64;
    match (seconds / 3600, seconds % 3600 / 60, seconds % 60) {
        (0, minutes, seconds) => format!("{minutes} min {seconds} s"),
        (hours, minutes, _) => format!("{hours} h {minutes} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::{duration, share};

    #[test]
    fn times_are_as_exact_as_they_are_short() {
        for (seconds, text) in [
            (0.161, "0.2 s"),
            (25.609, "25.6 s"),
            (59.97, "1 min 0 s"),
            (364.93, "6 min 5 s"),
            (3_725.0, "1 h 2 min"),
        ] {
            assert_eq!(duration(seconds), text);
        }
    }

    #[test]
    fn a_line_with_no_height_goes_through_the_middle() {
        assert_eq!(share(5, 5, 5), 0.5);
        assert_eq!(share(0, 10, 10), 1.0);
    }
}
