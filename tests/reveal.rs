//! The path across the top, and showing things in the Finder.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui::{Key, Modifiers, OutputCommand, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::disk::MacDisk;
use midden::session::Session;
use midden::settings::Store;
use midden::tree::Tree;
use tempfile::tempdir;

type TestResult = Result<(), Box<dyn Error>>;

const REVEAL: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

/// `films/old/reel`, in a Finder that marks what it was asked to show.
fn window(root: &Path) -> Harness<'static, App> {
    let mut tree = Tree::new(root);
    let films = tree.add_folder(tree.top(), "films");
    let old = tree.add_folder(films, "old");
    tree.add_file(old, "reel", 3_000_000);
    let mut app = App::new(Mac {
        home: PathBuf::from("/Users/sam"),
        store: Store::default(),
        scans: Cache::default(),
        disk: &MacDisk,
        drives: Vec::new,
        choose_folder: || None,
        reveal: |path| fs::write(mark(path), ""),
    });
    app.show(Session::showing(tree));
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    harness
}

fn mark(path: &Path) -> PathBuf {
    path.with_extension("shown")
}

fn press(harness: &mut Harness<'_, App>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run_steps(3);
}

#[test]
fn clicking_a_folder_in_the_path_goes_there_and_back_returns() {
    let root = Path::new("/disk");
    let mut harness = window(root);
    for _ in 0..2 {
        press(&mut harness, Modifiers::NONE, Key::ArrowDown);
        press(&mut harness, Modifiers::NONE, Key::Enter);
    }
    let old = Some(root.join("films/old"));
    assert_eq!(harness.state().folder(), old);

    harness.get_by_label("films").click();
    harness.run_steps(3);
    assert_eq!(harness.state().folder(), Some(root.join("films")));
    press(&mut harness, Modifiers::COMMAND, Key::OpenBracket);
    assert_eq!(harness.state().folder(), old);
    harness.get_by_label("disk").click();
    harness.run_steps(3);
    assert_eq!(harness.state().folder(), Some(root.to_owned()));
}

#[test]
fn reveals_what_is_selected_or_else_the_folder_on_show() -> TestResult {
    let folder = tempdir()?;
    let root = folder.path().join("disk");
    fs::create_dir_all(root.join("films"))?;
    let mut harness = window(&root);
    press(&mut harness, REVEAL, Key::R);
    assert!(mark(&root).exists());
    assert!(!mark(&root.join("films")).exists());

    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    press(&mut harness, REVEAL, Key::R);
    assert!(mark(&root.join("films")).exists());
    Ok(())
}

#[test]
fn says_so_if_it_has_gone_since_the_scan() {
    let mut harness = window(Path::new("/nowhere"));
    press(&mut harness, REVEAL, Key::R);
    let problem = "/nowhere isn't there any more";
    assert!(harness.query_by_label(problem).is_some());
    // Until you move on.
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    assert!(harness.query_by_label(problem).is_none());
}

#[test]
fn the_menu_on_a_row_reveals_it_or_copies_its_path() -> TestResult {
    let folder = tempdir()?;
    let root = folder.path().join("disk");
    fs::create_dir_all(root.join("films"))?;
    let mut harness = window(&root);
    harness.get_by_label("films, 3.0 MB").click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Reveal in Finder").click();
    harness.run_steps(3);
    assert!(mark(&root.join("films")).exists());

    harness.get_by_label("films, 3.0 MB").click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Copy Path").click();
    let mut copied = Vec::new();
    for _ in 0..4 {
        harness.step();
        copied.extend(harness.output().platform_output.commands.clone());
    }
    let path = root.join("films").display().to_string();
    let is_path =
        |command: &OutputCommand| matches!(command, OutputCommand::CopyText(text) if *text == path);
    assert!(copied.iter().any(is_path));
    Ok(())
}

#[test]
fn escape_closes_the_menu_and_nothing_else() {
    let root = Path::new("/disk");
    let mut harness = window(root);
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    harness.get_by_label("old, 3.0 MB").click_secondary();
    harness.run_steps(3);
    assert!(harness.query_by_label("Copy Path").is_some());
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(harness.query_by_label("Copy Path").is_none());
    assert_eq!(harness.state().folder(), Some(root.join("films")));
}

#[test]
fn the_drive_or_folder_scanned_is_named_at_every_level_and_in_the_title() {
    let mut harness = window(Path::new("/Volumes/Photos"));
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert!(harness.query_by_label("Photos").is_some());
    assert_eq!(harness.state().title(), "Photos – midden");
    press(&mut harness, REVEAL, Key::C);
    harness.step();
    assert_eq!(harness.state().title(), "midden");
}
