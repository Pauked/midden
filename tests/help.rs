//! The help window.

use eframe::egui::{Event, Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::keys::Command;
use midden::session::Session;
use midden::tree::Tree;

fn window(has_scan: bool) -> Harness<'static, App> {
    let mut app = App::new(Mac::inert("/Users/sam"));
    if has_scan {
        let mut tree = Tree::new("/disk");
        tree.add_file(tree.top(), "film.mkv", 5_000_000);
        app.show(Session::showing(tree));
    }
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    harness
}

fn press(harness: &mut Harness<'_, App>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run_steps(6);
}

fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(6);
}

fn says(harness: &Harness<'_, App>, text: &str) -> bool {
    harness.query_all_by_label_contains(text).next().is_some()
}

#[test]
fn has_a_page_for_each_question() {
    let mut harness = window(true);
    press(&mut harness, Modifiers::NONE, Key::F1);
    assert!(says(&harness, "Every block is a file or a folder"));
    for (page, text) in [
        ("Finding Files", "film*.mkv"),
        ("Sizes and Space", "Full Disk Access"),
        ("Moving to Trash", "midden never deletes anything"),
        ("What Is Kept", "~/Library/Caches/midden"),
        ("What Is Kept", "midden scan"),
        ("What Is Kept", "midden compare"),
    ] {
        click(&mut harness, page);
        assert!(says(&harness, text), "{page}");
    }
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(!says(&harness, "midden Help"));
}

#[test]
fn the_find_box_goes_straight_to_what_can_be_typed() {
    let mut harness = window(true);
    press(&mut harness, Modifiers::COMMAND, Key::F);
    harness.event(Event::Text("film".to_owned()));
    harness.run_steps(3);
    press(&mut harness, Modifiers::NONE, Key::F1);
    assert!(says(&harness, "Either ending"));
    // Only the help goes, not the search behind it.
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(!says(&harness, "Either ending"));
    assert!(says(&harness, "Done"));
    click(&mut harness, "?");
    assert!(says(&harness, "Either ending"));
}

#[test]
fn it_is_on_the_start_screen_too() {
    let mut harness = window(false);
    click(&mut harness, "Help");
    assert!(says(&harness, "Every block is a file or a folder"));
    click(&mut harness, "Close");
    assert!(!says(&harness, "Every block is a file or a folder"));
}

#[test]
fn about_leads_to_it() {
    let mut harness = window(true);
    click(&mut harness, "About");
    click(&mut harness, "Help");
    assert!(says(&harness, "Every block is a file or a folder"));
    assert!(!says(&harness, "Made by"));
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(!says(&harness, "midden Help"));
    assert!(!says(&harness, "Made by"));
}

#[test]
fn windows_in_front_open_at_their_full_size() {
    for command in [Command::Shortcuts, Command::Help] {
        let mut harness = window(true);
        harness.state_mut().ask(command);
        harness.run_steps(4);
        let close = |harness: &Harness<'_, App>| harness.get_by_label("Close").rect();
        let early = close(&harness);
        harness.run_steps(12);
        assert_eq!(early, close(&harness), "{command:?}");
    }
}

#[test]
fn close_is_at_the_bottom_right_and_other_buttons_at_the_left() {
    const WIDTH: f32 = 900.0;
    // Something at the left edge of each, and its other button.
    for (command, at_left, other) in [
        (Command::About, "Made by Paul Healey.", Some("Help")),
        (Command::ScanHistory, "Scan History", Some("Clear History")),
        (Command::Settings, "Appearance", None),
        (Command::Help, "midden Help", None),
        (Command::Shortcuts, "Keyboard Shortcuts", None),
    ] {
        let mut harness = window(true);
        harness.state_mut().ask(command);
        harness.run_steps(6);
        let left = harness.get_by_label(at_left).rect().left();
        // Each window is in the middle, so its right edge is as far in.
        let right = WIDTH - left;
        let close = harness.get_by_label("Close").rect();
        assert!((close.right() - right).abs() < 2.0, "{command:?} {close:?}");
        if let Some(other) = other {
            let other = harness.get_by_label(other).rect();
            assert!((other.left() - left).abs() < 2.0, "{command:?} {other:?}");
            assert!((other.center().y - close.center().y).abs() < 1.0);
        }
    }
}
