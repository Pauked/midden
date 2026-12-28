//! What the Trash is called. In a file of its own because it is settled once
//! for the whole program.

use std::error::Error;
use std::fs;
use std::thread;
use std::time::Duration;

use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::keys::Command;
use midden::words;
use tempfile::tempdir_in;

#[test]
fn says_bin_all_the_way_through_where_the_mac_does() -> Result<(), Box<dyn Error>> {
    words::call_the_trash("Bin");
    let folder = tempdir_in(env!("CARGO_TARGET_TMPDIR"))?;
    let root = folder.path().canonicalize()?;
    fs::create_dir(root.join("films"))?;
    fs::write(root.join("films/reel"), vec![1; 400_000])?;
    fs::write(root.join("note"), "hello")?;

    let mut app = App::new(Mac::inert("/Users/sam"));
    app.open(&root);
    let mut harness = Harness::builder()
        .with_size(vec2(1000.0, 800.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    let wait = |harness: &mut Harness<'_, App>| {
        for _ in 0..500 {
            harness.step();
            if !harness.state().is_busy() {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        harness.run_steps(3);
    };
    let says = |harness: &Harness<'_, App>, text: &str| {
        harness.query_all_by_label_contains(text).next().is_some()
    };
    wait(&mut harness);

    harness.state_mut().ask(Command::Shortcuts);
    // It takes a few frames to settle in the middle.
    harness.run_steps(6);
    assert!(says(&harness, "Move it to the Bin, after asking"));
    assert!(!says(&harness, "Trash"));
    harness.get_by_label("Close").click();
    harness.run_steps(6);
    assert!(!says(&harness, "Keyboard Shortcuts"));

    harness.state_mut().ask(Command::Help);
    harness.run_steps(6);
    harness.get_by_label("Moving to Bin").click();
    harness.run_steps(3);
    assert!(says(&harness, "once you empty the Bin"));
    assert!(!says(&harness, "Trash"));
    harness.get_by_label("Close").click();
    harness.run_steps(3);

    harness.get_by_label_contains("films, ").click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Move to Bin…").click();
    wait(&mut harness);
    assert!(says(&harness, "Move “films” to the Bin?"));
    assert!(says(&harness, "when you empty the Bin"));
    assert!(!says(&harness, "Trash"));
    harness.get_by_label("Move to Bin").click();
    wait(&mut harness);
    assert!(says(&harness, "Moved films to the Bin. Empty the Bin"));
    assert!(!says(&harness, "Trash"));
    Ok(())
}
