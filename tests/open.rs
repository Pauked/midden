//! Opening a file, and looking at one without opening it.

use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;

use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::keys::Command;
use midden::session::Session;
use midden::tree::Tree;
use tempfile::{TempDir, tempdir};

type TestResult = Result<(), Box<dyn Error>>;

/// Leaves a file beside the one opened, named after the app.
fn open(file: &Path, app: Option<&Path>) -> io::Result<()> {
    let app = app.and_then(Path::file_stem);
    let mark = app.map_or_else(|| "usual".into(), |app| app.to_string_lossy());
    fs::write(file.with_extension(&*mark), "")
}

/// A folder with `films` and `notes.txt` in it.
fn window() -> Result<(Harness<'static, App>, TempDir), Box<dyn Error>> {
    let folder = tempdir()?;
    fs::write(folder.path().join("notes.txt"), "hello")?;
    fs::create_dir(folder.path().join("films"))?;
    let mut tree = Tree::new(folder.path());
    tree.add_file(tree.top(), "notes.txt", 2_000_000);
    let films = tree.add_folder(tree.top(), "films");
    tree.add_file(films, "reel", 1_000_000);
    let mut app = App::new(Mac {
        open,
        choose_app: || Some("/Applications/Chosen.app".into()),
        quick_look: |path| fs::write(path.with_extension("looked"), ""),
        ..Mac::inert("/Users/sam")
    });
    app.show(Session::showing(tree));
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    Ok((harness, folder))
}

fn open_menu(harness: &mut Harness<'_, App>, row: &str) {
    harness.get_by_label(row).click_secondary();
    harness.run_steps(3);
}

fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(3);
}

#[test]
fn a_file_opens_in_its_usual_app_from_its_menu() -> TestResult {
    let (mut harness, folder) = window()?;
    open_menu(&mut harness, "notes.txt, 2.0 MB");
    // The other is in the row of buttons.
    let last = harness.get_all_by_label("Open").last();
    last.ok_or("not in the menu")?.click();
    harness.run_steps(3);
    assert!(folder.path().join("notes.usual").exists());
    Ok(())
}

#[test]
fn a_file_opens_in_another_app_that_is_picked() -> TestResult {
    let (mut harness, folder) = window()?;
    open_menu(&mut harness, "notes.txt, 2.0 MB");
    harness.get_by_label_contains("Open With").click();
    harness.run_steps(3);
    click(&mut harness, "Other…");
    assert!(folder.path().join("notes.Chosen").exists());
    Ok(())
}

#[test]
fn only_a_file_can_be_opened() -> TestResult {
    let (mut harness, _folder) = window()?;
    harness.state_mut().ask(Command::OpenFile);
    harness.run_steps(2);
    assert!(!harness.state().offers(Command::OpenFile), "none selected");
    open_menu(&mut harness, "films, 1.0 MB");
    assert!(harness.query_by_label("Reveal in Finder").is_some());
    assert!(harness.query_by_label("Quick Look").is_none());
    assert!(harness.query_by_label_contains("Open With").is_none());
    assert!(!harness.state().offers(Command::OpenFile));
    Ok(())
}

#[test]
fn space_looks_at_what_is_selected() -> TestResult {
    let (mut harness, folder) = window()?;
    harness.key_press(Key::ArrowDown);
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::NONE, Key::Space);
    harness.run_steps(3);
    assert!(folder.path().join("notes.looked").exists());
    Ok(())
}

#[test]
fn a_file_that_has_gone_is_not_opened() -> TestResult {
    let (mut harness, folder) = window()?;
    fs::remove_file(folder.path().join("notes.txt"))?;
    harness.key_press(Key::ArrowDown);
    harness.run_steps(3);
    harness.state_mut().ask(Command::OpenFile);
    harness.run_steps(3);
    assert!(!folder.path().join("notes.usual").exists());
    assert!(
        harness
            .query_by_label_contains("isn't there any more")
            .is_some()
    );
    Ok(())
}

#[test]
fn a_folder_has_no_preview_unless_it_is_shown_as_a_file() -> TestResult {
    let folder = tempdir()?;
    let mut tree = Tree::new(folder.path());
    for (name, size) in [("Atlas.app", 300), ("notes 1.2", 200), ("films", 100)] {
        fs::create_dir(folder.path().join(name))?;
        let inside = tree.add_folder(tree.top(), name);
        tree.add_file(inside, "contents", size);
    }
    let mut app = App::new(Mac {
        quick_look: |path| fs::write(path.join("looked"), ""),
        ..Mac::inert("/Users/sam")
    });
    app.show(Session::showing(tree));
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    // Nor has the folder on show, with nothing selected.
    for name in ["", "Atlas.app", "notes 1.2", "films"] {
        if !name.is_empty() {
            harness.key_press(Key::ArrowDown);
            harness.run_steps(3);
        }
        harness.key_press(Key::Space);
        harness.run_steps(3);
        let is_app = name == "Atlas.app";
        assert_eq!(
            folder.path().join(name).join("looked").exists(),
            is_app,
            "{name}"
        );
    }
    assert!(!harness.state().offers(Command::QuickLook));
    for (name, has_one) in [("Atlas.app", true), ("notes 1.2", false)] {
        harness
            .get_by_label_contains(&format!("{name}, "))
            .click_secondary();
        harness.run_steps(3);
        assert_eq!(
            harness.query_by_label("Quick Look").is_some(),
            has_one,
            "{name}"
        );
        harness.key_press(Key::Escape);
        harness.run_steps(3);
    }
    Ok(())
}
