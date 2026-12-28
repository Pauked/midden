//! The box for finding files, used as someone would.

use std::error::Error;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use eframe::egui::accesskit::Toggled;
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::keys::Command;
use midden::session::Session;
use midden::tree::{SharedTree, Tree};
use tempfile::tempdir_in;

type TestResult = Result<(), Box<dyn Error>>;
const SHIFT_COMMAND: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

/// `/disk` holds `films/holiday.mkv`, `films/Extras/clip.mp4`,
/// `films/Extras/notes.txt` and `readme.md`.
fn disk() -> Tree {
    let mut tree = Tree::new("/disk");
    let films = tree.add_folder(tree.top(), "films");
    tree.add_file(films, "holiday.mkv", 5_000_000);
    let extras = tree.add_folder(films, "Extras");
    tree.add_file(extras, "clip.mp4", 2_000_000);
    tree.add_file(extras, "notes.txt", 1_000_000);
    tree.add_file(tree.top(), "readme.md", 3_000_000);
    tree.sort();
    tree
}

fn window(app: App) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(vec2(1000.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    wait(&mut harness);
    harness
}

fn showing(tree: Tree) -> Harness<'static, App> {
    let mut app = App::new(Mac::inert("/Users/sam"));
    app.show(Session::showing(tree));
    window(app)
}

fn wait(harness: &mut Harness<'_, App>) {
    harness.run_steps(2);
    for _ in 0..1000 {
        if !harness.state().is_busy() {
            break;
        }
        thread::sleep(Duration::from_millis(2));
        harness.step();
    }
    harness.run_steps(3);
}

fn press(harness: &mut Harness<'_, App>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    wait(harness);
}

fn find(harness: &mut Harness<'_, App>, text: &str) {
    press(harness, Modifiers::COMMAND, Key::F);
    harness.event(eframe::egui::Event::Text(text.to_owned()));
    wait(harness);
}

fn go_to_films(harness: &mut Harness<'_, App>) {
    harness.get_by_label("films, 8.0 MB").click();
    wait(harness);
    press(harness, Modifiers::NONE, Key::ArrowRight);
    assert_eq!(folder(harness), Some("/disk/films".into()));
}

fn says(harness: &Harness<'_, App>, text: &str) -> bool {
    harness.query_all_by_label_contains(text).next().is_some()
}

fn is_marked(harness: &Harness<'_, App>, label: &str) -> bool {
    let row = harness.query_by_label(label);
    row.is_some_and(|row| row.accesskit_node().toggled() == Some(Toggled::True))
}

fn folder(harness: &Harness<'_, App>) -> Option<PathBuf> {
    harness.state().folder()
}

#[test]
fn lists_what_is_found_with_how_much_it_takes_up() {
    let mut harness = showing(disk());
    assert!(!says(&harness, "Found"));
    find(&mut harness, ".mkv .mp4");
    assert!(says(&harness, "2 found  ·  7.0 MB"));
    assert!(is_marked(&harness, "Found"));
    assert!(says(&harness, "holiday.mkv, 5.0 MB, in films"));
    assert!(says(&harness, "clip.mp4, 2.0 MB, in films/Extras"));
    assert!(!says(&harness, "readme.md, "));
}

#[test]
fn a_new_search_types_over_the_last() {
    let mut harness = showing(disk());
    find(&mut harness, ".mkv");
    find(&mut harness, "readme");
    assert!(says(&harness, "1 found  ·  3.0 MB"));
    assert!(says(&harness, "readme.md, 3.0 MB"));
}

#[test]
fn it_is_about_the_folder_on_show() {
    let mut harness = showing(disk());
    find(&mut harness, "readme");
    assert!(says(&harness, "1 found"));
    press(&mut harness, Modifiers::NONE, Key::Escape);
    go_to_films(&mut harness);
    find(&mut harness, "readme");
    assert!(says(
        &harness,
        "Nothing found here, but 1 in the whole scan"
    ));
    find(&mut harness, "zebra");
    assert!(says(&harness, "Nothing found"));
    assert!(!says(&harness, "whole scan"));
    find(&mut harness, "extras");
    assert!(says(&harness, "1 found  ·  3.0 MB"));
    press(&mut harness, Modifiers::NONE, Key::Enter);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert!(says(&harness, "Everything here is in something found"));
}

#[test]
fn return_goes_to_what_was_found_and_again_to_where_it_is() {
    let mut harness = showing(disk());
    find(&mut harness, "clip");
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert!(is_marked(&harness, "clip.mp4, 2.0 MB, in films/Extras"));
    assert_eq!(folder(&harness), Some("/disk".into()));
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(folder(&harness), Some("/disk/films/Extras".into()));
}

#[test]
fn a_new_search_lets_go_of_what_it_leaves_out() {
    let mut harness = showing(disk());
    find(&mut harness, "clip");
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert!(is_marked(&harness, "clip.mp4, 2.0 MB, in films/Extras"));
    find(&mut harness, ".mp4");
    assert!(is_marked(&harness, "clip.mp4, 2.0 MB, in films/Extras"));
    find(&mut harness, "readme");
    find(&mut harness, "clip");
    assert!(!is_marked(&harness, "clip.mp4, 2.0 MB, in films/Extras"));
}

#[test]
fn escape_puts_the_search_away_before_it_goes_up() {
    let mut harness = showing(disk());
    go_to_films(&mut harness);
    find(&mut harness, "clip");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(!says(&harness, "found"));
    assert_eq!(folder(&harness), Some("/disk/films".into()));
    assert!(is_marked(&harness, "This Folder"));
    // The same when the keyboard is with the list.
    find(&mut harness, "clip");
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(!says(&harness, "found"));
    assert_eq!(folder(&harness), Some("/disk/films".into()));
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert_eq!(folder(&harness), Some("/disk".into()));
}

#[test]
fn typing_is_only_typing() {
    let mut harness = showing(disk());
    go_to_films(&mut harness);
    find(&mut harness, "clip");
    // Plain keys that are shortcuts elsewhere.
    for key in [Key::Backspace, Key::ArrowLeft, Key::Space] {
        press(&mut harness, Modifiers::NONE, key);
    }
    harness.event(eframe::egui::Event::Text("?".to_owned()));
    wait(&mut harness);
    assert_eq!(folder(&harness), Some("/disk/films".into()));
    assert!(!says(&harness, "Keyboard Shortcuts"));
    // On a Mac this clears the text. It must never be about the files.
    assert!(!harness.state().offers(Command::Trash));
    press(&mut harness, Modifiers::COMMAND, Key::Backspace);
    assert!(!says(&harness, "to the Trash?"));
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    assert!(harness.state().offers(Command::Trash));
}

#[test]
fn only_these_leaves_everything_else_off_the_map() {
    let mut harness = showing(disk());
    assert!(!harness.state().offers(Command::OnlyFound));
    find(&mut harness, ".mkv");
    let map = |harness: &mut Harness<'_, App>| {
        // Right in the middle of the bottom of the map.
        harness.hover_at(eframe::egui::pos2(300.0, 600.0));
        harness.run_steps(3);
        says(harness, "/disk/films/holiday.mkv  ·  5.0 MB")
    };
    assert!(!map(&mut harness));
    press(&mut harness, SHIFT_COMMAND, Key::F);
    assert!(map(&mut harness));
    harness.get_by_label("Only These").click();
    wait(&mut harness);
    assert!(!map(&mut harness));
    press(&mut harness, SHIFT_COMMAND, Key::F);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(!map(&mut harness));
}

#[test]
fn the_other_lists_are_still_there_during_a_search() {
    let mut harness = showing(disk());
    find(&mut harness, ".mkv");
    press(&mut harness, Modifiers::COMMAND, Key::B);
    assert!(is_marked(&harness, "Biggest Files"));
    assert!(says(&harness, "readme.md, 3.0 MB"));
    harness.get_by_label("Found").click();
    wait(&mut harness);
    assert!(is_marked(&harness, "Found"));
    assert!(!says(&harness, "readme.md, "));
    harness.get_by_label("This Folder").click();
    wait(&mut harness);
    assert!(says(&harness, "films, 8.0 MB"));
}

#[test]
fn a_scan_that_is_still_going_is_looked_through_again() {
    let tree = Arc::new(SharedTree::new(Tree::new("/disk")));
    let (finish, wait_for_it) = std::sync::mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let _ = wait_for_it.recv();
        Ok(Vec::new())
    });
    let mut app = App::new(Mac::inert("/Users/sam"));
    app.show(Session::watching(Arc::clone(&tree), worker));
    let mut harness = Harness::builder()
        .with_size(vec2(1000.0, 700.0))
        .with_step_dt(0.1)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    let settle = |harness: &mut Harness<'_, App>| {
        for _ in 0..40 {
            harness.step();
            thread::sleep(Duration::from_millis(2));
        }
    };
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run_steps(2);
    harness.event(eframe::egui::Event::Text("film".to_owned()));
    settle(&mut harness);
    assert!(says(&harness, "Nothing found"));
    {
        let mut tree = tree.lock();
        let top = tree.top();
        tree.add_file(top, "film.mkv", 5_000_000);
    }
    settle(&mut harness);
    assert!(says(&harness, "1 found  ·  5.0 MB"));
    drop(finish);
    wait(&mut harness);
    assert!(says(&harness, "1 found  ·  5.0 MB"));
}

#[test]
fn the_search_goes_on_after_a_refresh_and_the_trash() -> TestResult {
    let folder = tempdir_in(env!("CARGO_TARGET_TMPDIR"))?;
    let base = folder.path().canonicalize()?;
    let root = base.join("disk");
    fs::create_dir_all(root.join("films"))?;
    fs::write(root.join("films/one.mkv"), vec![1; 400_000])?;
    fs::write(root.join("films/two.mkv"), vec![1; 200_000])?;
    let mut app = App::new(Mac {
        scans: Cache::new(base.join("scans")),
        trash: |path| fs::remove_file(path).map_err(io::Error::other),
        ..Mac::inert("/Users/sam")
    });
    app.open(&root);
    let mut harness = window(app);
    find(&mut harness, ".mkv");
    assert!(says(&harness, "2 found"));

    fs::write(root.join("three.mkv"), vec![1; 100_000])?;
    press(&mut harness, Modifiers::COMMAND, Key::R);
    assert!(says(&harness, "3 found"));

    press(&mut harness, Modifiers::NONE, Key::Enter);
    press(&mut harness, Modifiers::COMMAND, Key::Backspace);
    assert!(says(&harness, "Move “one.mkv” to the Trash?"));
    harness.get_by_label("Move to Trash").click();
    wait(&mut harness);
    assert!(says(&harness, "2 found"));
    assert!(!says(&harness, "one.mkv, "));
    Ok(())
}

/// Long enough for a search to be worth remembering.
fn leave_alone(harness: &mut Harness<'_, App>) {
    harness.run_steps(100);
}

fn searches(harness: &Harness<'_, App>) -> Vec<String> {
    let searches = &harness.state().settings().searches;
    searches.iter().map(str::to_owned).collect()
}

fn text(harness: &Harness<'_, App>) -> Option<String> {
    let text_box = harness.get_by_role(eframe::egui::accesskit::Role::TextInput);
    text_box.value()
}

#[test]
fn a_search_is_remembered_once_it_is_left_alone_or_done_with() {
    let mut harness = showing(disk());
    find(&mut harness, "cl");
    assert!(searches(&harness).is_empty());
    leave_alone(&mut harness);
    assert_eq!(searches(&harness), ["cl"]);
    // Still the same one.
    harness.event(eframe::egui::Event::Text("ip".to_owned()));
    wait(&mut harness);
    leave_alone(&mut harness);
    assert_eq!(searches(&harness), ["clip"]);

    find(&mut harness, "readme");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert_eq!(searches(&harness), ["readme", "clip"]);
    // Nothing is called that.
    find(&mut harness, "zebra");
    leave_alone(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert_eq!(searches(&harness), ["readme", "clip"]);
    // A new one that starts like the last is still a new one.
    find(&mut harness, "read");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert_eq!(searches(&harness), ["read", "readme", "clip"]);
}

#[test]
fn an_earlier_search_can_be_picked_or_all_of_them_cleared() {
    let mut harness = showing(disk());
    press(&mut harness, Modifiers::COMMAND, Key::F);
    assert!(harness.query_by_label("Recent").is_none());
    for text in [".mkv", "readme"] {
        find(&mut harness, text);
        press(&mut harness, Modifiers::NONE, Key::Escape);
    }
    press(&mut harness, Modifiers::COMMAND, Key::F);
    harness.get_by_label("Recent").click();
    wait(&mut harness);
    harness.get_by_label(".mkv").click();
    wait(&mut harness);
    assert_eq!(text(&harness).as_deref(), Some(".mkv"));
    assert!(says(&harness, "1 found  ·  5.0 MB"));

    harness.get_by_label("Recent").click();
    wait(&mut harness);
    harness.get_by_label("Clear Recent Searches").click();
    wait(&mut harness);
    leave_alone(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(searches(&harness).is_empty());
}

#[test]
fn up_goes_back_through_searches_and_round_to_what_was_typed() {
    let mut harness = showing(disk());
    for text in [".mkv", "readme"] {
        find(&mut harness, text);
        press(&mut harness, Modifiers::NONE, Key::Escape);
    }
    find(&mut harness, "no");
    for expected in ["readme", ".mkv", "no", "readme"] {
        press(&mut harness, Modifiers::NONE, Key::ArrowUp);
        assert_eq!(text(&harness).as_deref(), Some(expected));
    }
    assert!(says(&harness, "1 found  ·  3.0 MB"));
    assert_eq!(folder(&harness), Some("/disk".into()));
    // Down still goes to what was found.
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    assert!(is_marked(&harness, "readme.md, 3.0 MB"));
}

#[test]
fn searches_are_kept_with_the_settings() -> TestResult {
    let mut settings = midden::settings::Settings::default();
    settings.searches.add("graph*.pas", None);
    let text = toml::to_string(&settings)?;
    assert_eq!(
        toml::from_str::<midden::settings::Settings>(&text)?,
        settings
    );
    Ok(())
}
