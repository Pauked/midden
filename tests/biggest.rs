//! The list of the biggest files.

use std::path::{Path, PathBuf};

use eframe::egui::accesskit::Toggled;
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use midden::app::{App, Mac};
use midden::biggest;
use midden::cache::Cache;
use midden::disk::MacDisk;
use midden::session::Session;
use midden::settings::Store;
use midden::tree::{NodeId, Tree};

/// `/disk` holds `films/old/reel`, `films/clip` and `song`.
fn disk() -> Tree {
    let mut tree = Tree::new("/disk");
    let films = tree.add_folder(tree.top(), "films");
    let old = tree.add_folder(films, "old");
    tree.add_file(old, "reel", 3_000_000);
    tree.add_file(films, "clip", 1_000_000);
    tree.add_file(tree.top(), "song", 2_000_000);
    tree
}

fn names(tree: &Tree, files: &[NodeId]) -> Vec<String> {
    let name = |&file| tree.name(file).to_string_lossy().into_owned();
    files.iter().map(name).collect()
}

fn window() -> Harness<'static, App> {
    let mut app = App::new(Mac {
        home: PathBuf::from("/Users/sam"),
        store: Store::default(),
        scans: Cache::default(),
        disk: &MacDisk,
        drives: Vec::new,
        choose_folder: || None,
        reveal: |_| Ok(()),
        trash: |_| Ok(()),
        log: None,
    });
    app.show(Session::showing(disk()));
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    harness
}

fn press(harness: &mut Harness<'_, App>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run_steps(3);
}

fn is_marked(harness: &Harness<'_, App>, label: &str) -> bool {
    let row = harness.get_by_label(label);
    row.accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn finds_the_largest_files_at_any_depth() {
    let tree = disk();
    let all = biggest::files(&tree, tree.root(), 100);
    assert_eq!(names(&tree, &all), ["reel", "song", "clip"]);
    let two = biggest::files(&tree, tree.root(), 2);
    assert_eq!(names(&tree, &two), ["reel", "song"]);
}

#[test]
fn only_looks_in_the_folder_asked_about() -> Result<(), &'static str> {
    let tree = disk();
    let films = tree.folder_at(Path::new("/disk/films")).ok_or("no films")?;
    let files = biggest::files(&tree, films, 100);
    assert_eq!(names(&tree, &files), ["reel", "clip"]);
    Ok(())
}

#[test]
fn files_of_the_same_size_go_by_name_wherever_they_are() {
    let mut tree = Tree::new("/disk");
    tree.add_file(tree.top(), "b", 5);
    let deep = tree.add_folder(tree.top(), "z");
    tree.add_file(deep, "a", 5);
    let files = biggest::files(&tree, tree.root(), 100);
    assert_eq!(names(&tree, &files), ["a", "b"]);
}

#[test]
fn the_list_can_show_the_biggest_files_and_where_they_are() {
    let mut harness = window();
    harness.get_by_label("Biggest Files").click();
    harness.run_steps(3);
    harness.get_by_label("reel, 3.0 MB, in films/old");
    harness.get_by_label("clip, 1.0 MB, in films");
    harness.get_by_label("song, 2.0 MB");
    assert!(harness.query_by_label("films, 4.0 MB").is_none());

    harness.get_by_label("This Folder").click();
    harness.run_steps(3);
    harness.get_by_label("films, 4.0 MB");
}

#[test]
fn opening_a_big_file_goes_to_its_folder_and_back_returns() {
    let mut harness = window();
    press(&mut harness, Modifiers::COMMAND, Key::B);
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    assert!(is_marked(&harness, "reel, 3.0 MB, in films/old"));
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(
        harness.state().folder(),
        Some(PathBuf::from("/disk/films/old"))
    );
    assert!(is_marked(&harness, "reel, 3.0 MB"));

    press(&mut harness, Modifiers::COMMAND, Key::OpenBracket);
    assert_eq!(harness.state().folder(), Some(PathBuf::from("/disk")));
}

#[test]
fn the_shortcut_brings_back_a_hidden_list() {
    let mut harness = window();
    press(&mut harness, Modifiers::COMMAND, Key::L);
    press(&mut harness, Modifiers::COMMAND, Key::B);
    harness.get_by_label("song, 2.0 MB");
    press(&mut harness, Modifiers::COMMAND, Key::B);
    harness.get_by_label("films, 4.0 MB");
}
