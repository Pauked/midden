//! The box for finding files by name. It looks through the scan on another
//! thread, so typing never waits.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{Button, Id, Key, Modifiers, Panel, TextEdit, Ui};
use tracing::debug;

use crate::find::{Found, Pattern};
use crate::history::History;
use crate::size;
use crate::tree::{NodeId, SharedTree, Tree};
use crate::window::REDRAW_EVERY;

const HINT: &str = "readme, .mkv .mp4 or film*.mkv";
/// How long to leave a search alone, in seconds, before it is worth remembering.
const SETTLED: f64 = 1.5;
/// How much of a scan's time may go on looking through what it has so far.
const SHARE_OF_SCAN: f64 = 0.05;

#[derive(Default)]
pub struct Search {
    is_open: bool,
    text: String,
    /// The map shows only what is found.
    is_only: bool,
    /// The list shows it.
    is_listed: bool,
    wants_focus: bool,
    /// What the text was last looked for as. `None` once something in the scan
    /// has changed.
    looked_for: Option<Pattern>,
    look: Option<Look>,
    found: Option<Found>,
    /// When to look again, during a scan.
    next_time: f64,
    /// Goes up with every change to what is shown.
    version: u64,
    memory: Memory,
}

/// What there is to remember of the text.
#[derive(Default)]
struct Memory {
    /// When it last changed.
    changed: f64,
    /// It has found something, so it is worth remembering.
    is_useful: bool,
    /// What it was remembered as, while it is still being typed.
    unfinished: Option<String>,
    /// Text that was put away, to be remembered next time there is a chance.
    put_away: Option<String>,
    /// What was typed before going back through earlier searches.
    typed: Option<String>,
}

/// One that is under way.
struct Look {
    stop: Arc<AtomicBool>,
    worker: JoinHandle<Option<Found>>,
    start: Instant,
}

impl Drop for Look {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The box to type in.
#[must_use]
pub fn box_id() -> Id {
    Id::unique("find")
}

impl Search {
    /// Shows the box, ready to type in.
    pub fn open(&mut self) {
        self.put_text_away();
        self.is_open = true;
        self.is_listed = true;
        self.wants_focus = true;
    }

    /// Puts it all away. `false` if it was already.
    pub fn close(&mut self) -> bool {
        let was_open = self.is_open;
        self.put_text_away();
        *self = Self {
            version: self.version + 1,
            memory: std::mem::take(&mut self.memory),
            ..Self::default()
        };
        was_open
    }

    fn put_text_away(&mut self) {
        // Not one that has been remembered already, as it may since have been cleared.
        let is_new = self.memory.unfinished.as_ref() != Some(&self.text);
        let is_useful = self.memory.is_useful && is_new;
        let earlier = self.memory.put_away.take();
        self.memory = Memory {
            put_away: is_useful.then(|| self.text.clone()).or(earlier),
            unfinished: self.memory.unfinished.take().filter(|_| is_useful),
            ..Memory::default()
        };
    }

    #[must_use]
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Whether it is still looking.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.look.is_some()
    }

    #[must_use]
    pub fn found(&self) -> Option<&Found> {
        self.found.as_ref()
    }

    /// What is found, if the map is to show nothing else.
    #[must_use]
    pub fn only(&self) -> Option<&Found> {
        self.found().filter(|_| self.is_only)
    }

    pub fn toggle_only(&mut self) {
        self.is_only = !self.is_only;
        self.version += 1;
    }

    /// Whether the list is of what is found.
    #[must_use]
    pub fn is_listed(&self) -> bool {
        self.is_listed && self.found.is_some()
    }

    pub fn list(&mut self, is_listed: bool) {
        self.is_listed = is_listed;
    }

    #[must_use]
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Has another look, as something in the scan has changed. What was found is
    /// shown until then.
    pub fn look_again(&mut self) {
        self.looked_for = None;
    }

    /// The same search, to be made in another tree.
    #[must_use]
    pub fn moved(&mut self) -> Self {
        let moved = std::mem::take(self);
        Self {
            looked_for: None,
            look: None,
            found: None,
            version: moved.version + 1,
            ..moved
        }
    }

    /// The box, and how much was found in `folder`. `true` if help is wanted.
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        tree: &Tree,
        folder: NodeId,
        history: &mut History,
    ) -> bool {
        if let Some(text) = self.memory.put_away.take() {
            history.add(&text, self.memory.unfinished.take().as_deref());
        }
        if !self.is_open {
            return false;
        }
        let mut wants_help = false;
        Panel::top("find").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(26.0);
                ui.label("Find");
                self.text_box(ui, history);
                self.recent(ui, history);
                let help = ui.button("?").on_hover_text("What can be typed here");
                wants_help = help.clicked();
                if let Some(found) = &self.found {
                    if ui.checkbox(&mut self.is_only, "Only These").changed() {
                        self.version += 1;
                    }
                    ui.label(summary(tree, found, folder));
                }
                if ui.button("Done").clicked() {
                    self.close();
                }
            });
        });
        self.remember(ui, tree, history);
        wants_help
    }

    /// Once it has been left alone for a moment, and only if it found something,
    /// so not every letter on the way there.
    fn remember(&mut self, ui: &Ui, tree: &Tree, history: &mut History) {
        let found = self.found.as_ref().filter(|_| !self.is_busy());
        if found.is_some_and(|found| found.count_in(tree.root()) > 0) {
            self.memory.is_useful = true;
        }
        if !self.memory.is_useful || self.memory.unfinished.as_ref() == Some(&self.text) {
            return;
        }
        let left = self.memory.changed + SETTLED - ui.input(|input| input.time);
        if left > 0.0 {
            ui.request_repaint_after_secs(left as f32);
            return;
        }
        let unfinished = self.memory.unfinished.replace(self.text.clone());
        history.add(&self.text, unfinished.as_deref());
    }

    /// The menu of earlier searches.
    fn recent(&mut self, ui: &mut Ui, history: &mut History) {
        if history.is_empty() {
            return;
        }
        let menu = ui.menu_button("Recent", |ui| {
            let picked = history.iter().find(|text| {
                let row = Button::new(*text).truncate();
                ui.add(row).clicked()
            });
            let picked = picked.map(str::to_owned);
            ui.separator();
            if ui.button("Clear Recent Searches").clicked() {
                history.clear();
                // Nor is the one in the box to come back.
                self.memory.unfinished = Some(self.text.clone());
            }
            picked
        });
        menu.response
            .on_hover_text("Earlier searches. Up goes back through them");
        if let Some(text) = menu.inner.flatten() {
            self.open();
            self.replace_text(ui, text);
        }
    }

    fn replace_text(&mut self, ui: &Ui, text: String) {
        self.text = text;
        self.text_changed(ui);
        self.wants_focus = true;
    }

    fn text_changed(&mut self, ui: &Ui) {
        self.is_listed = true;
        self.memory.is_useful = false;
        self.memory.changed = ui.input(|input| input.time);
    }

    /// Up goes back through earlier searches, and after the last of them to what
    /// was typed.
    fn go_back(&mut self, ui: &Ui, history: &History) {
        let is_up =
            |input: &mut eframe::egui::InputState| input.consume_key(Modifiers::NONE, Key::ArrowUp);
        if history.is_empty() || !ui.memory(|memory| memory.has_focus(box_id())) {
            return;
        }
        if !ui.input_mut(is_up) {
            return;
        }
        let typed = self.memory.typed.get_or_insert_with(|| self.text.clone());
        let text = history.before(&self.text).unwrap_or(typed).to_owned();
        self.replace_text(ui, text);
    }

    fn text_box(&mut self, ui: &mut Ui, history: &History) {
        let id = box_id();
        self.go_back(ui, history);
        let width = (ui.available_width() * 0.4).clamp(100.0, 360.0);
        let text_box = TextEdit::singleline(&mut self.text).id(id);
        let text_box = text_box.hint_text(HINT).desired_width(width);
        let response = ui.add(text_box);
        if std::mem::take(&mut self.wants_focus) {
            response.request_focus();
            // To type over what was there.
            let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let end = CCursor::new(self.text.chars().count());
            let all = CCursorRange::two(CCursor::new(0), end);
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), id);
        }
        if response.changed() {
            self.memory.typed = None;
            self.text_changed(ui);
        }
    }

    /// Starts looking when there is a reason to, and takes what was found.
    pub fn update(&mut self, ui: &Ui, tree: &Arc<SharedTree>, is_scanning: bool) {
        let time = ui.input(|input| input.time);
        if let Some(mut look) = self.look.take_if(|look| look.worker.is_finished()) {
            let took = look.start.elapsed();
            let worker = std::mem::replace(&mut look.worker, thread::spawn(|| None));
            if let Some(found) = worker.join().ok().flatten() {
                debug!(?took, "looked through the scan");
                self.found = Some(found);
                self.version += 1;
            }
            self.next_time = time + (took.as_secs_f64() / SHARE_OF_SCAN).max(REDRAW_EVERY);
        }

        let pattern = Pattern::new(&self.text).filter(|_| self.is_open);
        if pattern.is_none() {
            self.look = None;
            self.looked_for = None;
            self.version += u64::from(self.found.take().is_some());
            return;
        }
        let is_due = is_scanning && self.look.is_none() && time >= self.next_time;
        if pattern == self.looked_for && !is_due {
            return;
        }
        self.looked_for.clone_from(&pattern);
        let stop = Arc::new(AtomicBool::new(false));
        let worker = thread::spawn({
            let (tree, stop, ctx) = (Arc::clone(tree), Arc::clone(&stop), ui.ctx().clone());
            move || {
                let found = Found::look(&tree.read(), &pattern?, &stop);
                ctx.request_repaint();
                found
            }
        });
        // Any before it stops.
        self.look = Some(Look {
            stop,
            worker,
            start: Instant::now(),
        });
    }
}

fn summary(tree: &Tree, found: &Found, folder: NodeId) -> String {
    let count = found.count_in(folder);
    let bytes = size::format(found.size(tree, folder));
    if found.has(folder) {
        return format!("Everything here is in something found  ·  {bytes}");
    }
    let everywhere = found.count_in(tree.root());
    match (count, everywhere) {
        (0, 0) => "Nothing found".to_owned(),
        (0, _) => format!(
            "Nothing found here, but {} in the whole scan",
            size::count(everywhere.into())
        ),
        _ => format!("{} found  ·  {bytes}", size::count(count.into())),
    }
}
