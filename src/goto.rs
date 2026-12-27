//! The Go to Folder box: type part of a path or name, pick from what fits.

use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{Id, Key, Modifiers, TextEdit, Ui};

use crate::disk::Disk;
use crate::query::{self, Query};
use crate::tree::SharedTree;

const MOST_SUGGESTIONS: usize = 10;

/// Places to look in besides the disk.
pub struct Known<'a> {
    pub disk: &'static dyn Disk,
    pub home: &'a Path,
    /// Drives and favourites.
    pub places: &'a [PathBuf],
    pub scan: Option<&'a SharedTree>,
}

#[derive(Default)]
pub struct GoTo {
    text: String,
    suggestions: Vec<PathBuf>,
    chosen: Option<usize>,
    lister: Lister,
    problem: Option<String>,
    suggested_for: Option<String>,
    wants_focus: bool,
}

impl GoTo {
    /// Starts again with an empty box, ready to type in.
    pub fn reset(&mut self) {
        *self = Self {
            wants_focus: true,
            ..Self::default()
        };
    }

    /// Ready to type in, keeping what is there.
    pub fn take_focus(&mut self) {
        self.wants_focus = true;
    }

    pub fn show_problem(&mut self, problem: String) {
        self.problem = Some(problem);
    }

    /// Whether the arrows are free to leave the box.
    pub fn is_idle(&self, ui: &Ui) -> bool {
        self.text.is_empty() && ui.memory(|memory| memory.has_focus(box_id()))
    }

    /// Returns the folder to go to, once one is picked.
    pub fn draw(&mut self, ui: &mut Ui, known: &Known<'_>) -> Option<PathBuf> {
        let id = box_id();
        let has_focus = ui.memory(|memory| memory.has_focus(id));
        let has_suggestions = !self.suggestions.is_empty();
        // Taken before the box sees them, as it would move the cursor or let go.
        // With nothing to pick from, they are for moving to what is below.
        let pressed = |key| {
            has_focus
                && has_suggestions
                && ui.input_mut(|input| input.consume_key(Modifiers::NONE, key))
        };
        let enter =
            has_focus && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        let tab = pressed(Key::Tab);
        let (up, down) = (pressed(Key::ArrowUp), pressed(Key::ArrowDown));
        if up || down {
            self.choose_next(down);
        }
        if tab && let Some(path) = self.suggestions.get(self.chosen.unwrap_or(0)) {
            self.text = format!("{}/", path.display()).replace("//", "/");
            put_cursor_at_end(ui, id, &self.text);
        }

        let response = ui.add(
            TextEdit::singleline(&mut self.text)
                .id(id)
                .hint_text("Go to a folder: type a path, or part of a name")
                .desired_width(f32::INFINITY)
                .lock_focus(has_suggestions),
        );
        if std::mem::take(&mut self.wants_focus) {
            response.request_focus();
        }
        let query = Query::new(&self.text, known.home);
        self.suggest(ui, &query, known);

        let mut picked = enter.then(|| self.pick(&query)).flatten();
        for (index, path) in self.suggestions.iter().enumerate() {
            let label = shorten(path, known.home);
            if ui
                .selectable_label(self.chosen == Some(index), label)
                .clicked()
            {
                picked = Some(path.clone());
            }
        }
        if let Some(problem) = &self.problem {
            ui.colored_label(ui.visuals().error_fg_color, problem);
        }
        picked
    }

    fn choose_next(&mut self, forwards: bool) {
        let count = self.suggestions.len();
        if count > 0 {
            self.chosen = Some(match (self.chosen, forwards) {
                (None, true) => 0,
                (None, false) => count - 1,
                (Some(index), true) => (index + 1) % count,
                (Some(index), false) => (index + count - 1) % count,
            });
        }
    }

    fn pick(&mut self, query: &Query) -> Option<PathBuf> {
        let chosen = self.chosen.and_then(|index| self.suggestions.get(index));
        let picked = chosen.or(query.path.as_ref()).cloned();
        if picked.is_none() && !query.part.is_empty() {
            self.problem = Some(format!("no folder found called {}", query.part));
        }
        picked
    }

    /// Looks again when the text changes or the disk answers.
    fn suggest(&mut self, ui: &Ui, query: &Query, known: &Known<'_>) {
        let is_edited = self.suggested_for.as_ref() != Some(&self.text);
        if self.text.is_empty() {
            self.suggestions.clear();
            self.chosen = None;
        } else {
            let has_answer = self.lister.look_in(known.disk, &query.folder);
            if self.lister.is_busy() {
                ui.ctx().request_repaint_after(Duration::from_millis(30));
            }
            if is_edited || has_answer {
                self.suggestions = self.find(query, known);
                // A finished path means the folder itself, not its first item.
                let is_partial = !query.part.is_empty() && !self.suggestions.is_empty();
                self.chosen = is_partial.then_some(0);
            }
        }
        if is_edited {
            if self.suggested_for.is_some() {
                self.problem = None;
            }
            self.suggested_for = Some(self.text.clone());
        }
    }

    fn find(&self, query: &Query, known: &Known<'_>) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = Vec::new();
        if query.path.is_none() {
            let part = query.part.to_lowercase();
            let fits = |path: &&PathBuf| {
                let name = path.file_name().unwrap_or(path.as_os_str());
                name.to_string_lossy().to_lowercase().contains(&part)
            };
            found.extend(known.places.iter().filter(fits).cloned());
        }
        let names = query::matching(self.lister.names(&query.folder), &query.part);
        found.extend(names.into_iter().map(|name| query.folder.join(name)));
        if let (None, Some(scan)) = (&query.path, known.scan) {
            let tree = scan.lock();
            let folders = query::matching_in_scan(&tree, &query.part, MOST_SUGGESTIONS);
            // Room for these even if a lot was found elsewhere.
            found.truncate(MOST_SUGGESTIONS / 2);
            found.extend(folders.into_iter().map(|folder| tree.path(folder)));
        }
        let mut suggestions: Vec<PathBuf> = Vec::new();
        for path in found {
            if !suggestions.contains(&path) {
                suggestions.push(path);
            }
        }
        suggestions.truncate(MOST_SUGGESTIONS);
        suggestions
    }
}

/// A path with the home folder as `~`.
pub fn shorten(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(below) if below.as_os_str().is_empty() => "~".to_owned(),
        Ok(below) => format!("~/{}", below.display()),
        Err(_) => path.display().to_string(),
    }
}

fn put_cursor_at_end(ui: &Ui, id: Id, text: &str) {
    if let Some(mut state) = TextEdit::load_state(ui.ctx(), id) {
        let end = CCursor::new(text.chars().count());
        state.cursor.set_char_range(Some(CCursorRange::one(end)));
        state.store(ui.ctx(), id);
    }
}

/// Reads the names of the folders in a folder in the background, because a
/// sleeping drive can take seconds to answer.
#[derive(Default)]
struct Lister {
    listed: Option<(PathBuf, Vec<String>)>,
    worker: Option<(PathBuf, JoinHandle<Vec<String>>)>,
}

impl Lister {
    /// Asks for `folder` unless it is known. `true` when an answer has arrived.
    fn look_in(&mut self, disk: &'static dyn Disk, folder: &Path) -> bool {
        let done = self.worker.take_if(|(_, worker)| worker.is_finished());
        let has_answer = done.is_some();
        if let Some((folder, worker)) = done {
            self.listed = Some((folder, worker.join().unwrap_or_default()));
        }
        let is_known = self
            .listed
            .as_ref()
            .is_some_and(|(known, _)| known == folder);
        if !is_known && self.worker.is_none() {
            let path = folder.to_owned();
            let worker = thread::spawn({
                let path = path.clone();
                move || disk.folders_in(&path)
            });
            self.worker = Some((path, worker));
        }
        has_answer
    }

    fn is_busy(&self) -> bool {
        self.worker.is_some()
    }

    fn names(&self, folder: &Path) -> &[String] {
        match &self.listed {
            Some((known, names)) if known == folder => names,
            _ => &[],
        }
    }
}

fn box_id() -> Id {
    Id::unique("go to folder")
}
