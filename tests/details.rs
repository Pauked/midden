//! The details above the list, which stay in sight.

use std::error::Error;
use std::path::Path;
use std::thread;
use std::time::Duration;

use eframe::egui::{Event, Key, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::App;
use midden::demo;
use midden::keys::Command;
use tempfile::{TempDir, tempdir};

/// Said about any folder.
const NEWEST: &str = "Newest file changed";

/// Said instead, when there is nothing to add to what was scanned.
const NOTHING: &str = "Point at something, or select it";

type TestResult = Result<(), Box<dyn Error>>;

/// Showing the details above the list, and not at the pointer.
fn window(folder: &TempDir) -> Result<Harness<'static, App>, Box<dyn Error>> {
    let app = App::new(demo::mac(folder.path())?);
    let mut harness = Harness::builder()
        .with_size(vec2(1100.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    harness.state_mut().ask(Command::Settings);
    harness.run_steps(6);
    harness.get_by_label("Details above the list").click();
    harness.get_by_label("Details at the pointer").click();
    harness.run_steps(3);
    harness.get_by_label("Close").click();
    harness.run_steps(3);
    harness.state_mut().open(Path::new("/Users/alex"));
    while harness.state().is_busy() {
        thread::sleep(Duration::from_millis(5));
        harness.step();
    }
    harness.run_steps(3);
    Ok(harness)
}

fn tabs(harness: &Harness<'_, App>) -> Rect {
    harness.get_by_label("Biggest Files").rect()
}

#[test]
fn they_follow_the_pointer_and_go_back_to_the_folder() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    let share = "63.1 GB, 10% of alex";
    // Until something is pointed at, only what was scanned has anything to say.
    assert!(harness.query_by_label_contains(NEWEST).is_some());
    assert!(harness.query_by_label(NOTHING).is_some());
    assert!(harness.query_by_label(share).is_none());
    let before = tabs(&harness);

    let place = harness.get_by_label_contains("Developer, ").rect().center();
    harness.event(Event::PointerMoved(place));
    harness.run_steps(3);
    let said = harness.get_by_label(share).rect();
    assert!(said.bottom() < tabs(&harness).top());
    assert_eq!(tabs(&harness), before, "the list has moved");

    harness.event(Event::PointerMoved(pos2(5.0, 5.0)));
    harness.run_steps(3);
    assert!(harness.query_by_label(share).is_none());
    Ok(())
}

#[test]
fn they_follow_the_arrow_keys() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.key_press(Key::ArrowDown);
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("% of alex").is_some());
    Ok(())
}

#[test]
fn they_are_only_there_if_asked_for() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    assert!(harness.query_by_label_contains(NEWEST).is_some());
    harness.state_mut().ask(Command::Settings);
    harness.run_steps(6);
    harness.get_by_label("Details above the list").click();
    harness.run_steps(3);
    assert!(harness.query_by_label_contains(NEWEST).is_none());
    Ok(())
}

/// The size and number of files of all that was scanned.
const WHOLE: &str = "586 GB, 6,190 files";

#[test]
fn what_was_scanned_stays_at_the_top_whatever_is_selected() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    let before = harness.get_by_label(WHOLE).rect();
    assert!(before.bottom() < tabs(&harness).top());

    harness.key_press(Key::ArrowDown);
    harness.run_steps(3);
    let said = harness.get_by_label_contains("% of alex").rect();
    assert!(said.top() > before.bottom());
    assert_eq!(harness.get_by_label(WHOLE).rect(), before);

    // In a folder, it is still about everything, and the rest about the folder.
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert_eq!(harness.get_by_label(WHOLE).rect(), before);
    assert_eq!(harness.query_all_by_label_contains(NEWEST).count(), 2);
    Ok(())
}

#[test]
fn clicking_what_was_scanned_lets_go_of_what_is_selected() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.key_press(Key::ArrowDown);
    harness.run_steps(3);
    assert!(harness.query_by_label(NOTHING).is_none());
    let heading = harness.query_all_by_label("alex").next();
    heading.ok_or("no heading")?.click_accesskit();
    harness.run_steps(3);
    assert!(harness.query_by_label(NOTHING).is_some());
    Ok(())
}
