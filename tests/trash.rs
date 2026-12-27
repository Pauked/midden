//! Moving things to the Trash, which here is a folder beside the disk.

use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::keys::Command;
use tempfile::{TempDir, tempdir_in};

type TestResult = Result<(), Box<dyn Error>>;

struct Disk {
    _folder: TempDir,
    root: PathBuf,
}

/// `films/old/reel`, `films/new` and `note`, in a place midden allows.
fn disk() -> Result<Disk, Box<dyn Error>> {
    let folder = tempdir_in(env!("CARGO_TARGET_TMPDIR"))?;
    let root = folder.path().canonicalize()?.join("disk");
    fs::create_dir_all(root.join("films/old"))?;
    fs::write(root.join("films/old/reel"), vec![1; 400_000])?;
    fs::write(root.join("films/new"), vec![1; 200_000])?;
    fs::write(root.join("note"), "hello")?;
    Ok(Disk {
        _folder: folder,
        root,
    })
}

/// Next to the scanned folder.
fn trash(path: &Path) -> io::Result<()> {
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let disk = path.ancestors().find(|above| above.ends_with("disk"));
    let beside = disk.and_then(Path::parent).ok_or(io::ErrorKind::NotFound)?;
    fs::rename(path, beside.join(name))
}

fn open(disk: &Disk, trash: fn(&Path) -> io::Result<()>) -> Harness<'static, App> {
    let mut app = App::new(Mac {
        scans: Cache::new(disk.root.with_file_name("scans")),
        trash,
        ..Mac::inert("/Users/sam")
    });
    app.open(&disk.root);
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    wait(&mut harness);
    harness
}

fn wait(harness: &mut Harness<'_, App>) {
    for _ in 0..500 {
        harness.step();
        if !harness.state().is_busy() {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(3);
}

fn ask(harness: &mut Harness<'_, App>, command: Command) {
    harness.state_mut().ask(command);
    harness.run_steps(3);
}

fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    wait(harness);
}

fn says(harness: &Harness<'_, App>, text: &str) -> bool {
    harness.query_all_by_label_contains(text).next().is_some()
}

#[test]
fn asks_first_then_moves_it_and_takes_it_off_the_map() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk, trash);
    ask(&mut harness, Command::SelectNext);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Backspace);
    harness.run_steps(3);
    assert!(says(&harness, "Move “films” to the Trash?"));
    assert!(says(&harness, "in 2 files, when scanned"));
    assert!(disk.root.join("films").exists());

    click(&mut harness, "Move to Trash");
    assert!(!disk.root.join("films").exists());
    assert!(disk.root.with_file_name("films").join("old/reel").exists());
    assert!(says(&harness, "Moved films to the Trash"));
    assert!(!says(&harness, "films, "));
    assert!(says(&harness, "note, "));

    // The saved scan has no trace of it either.
    let mut again = open(&disk, trash);
    assert!(says(&again, "Showing a saved scan"));
    assert!(!says(&again, "films, "));
    ask(&mut again, Command::SelectNext);
    assert!(says(&again, "note"));
    Ok(())
}

#[test]
fn cancel_or_escape_leaves_it_alone() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk, trash);
    ask(&mut harness, Command::SelectNext);
    ask(&mut harness, Command::Trash);
    // Nothing behind the question can be reached.
    assert!(!harness.state().offers(Command::Refresh));
    click(&mut harness, "Cancel");
    assert!(!says(&harness, "to the Trash?"));

    ask(&mut harness, Command::Trash);
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    assert!(!says(&harness, "to the Trash?"));
    assert!(disk.root.join("films").exists());
    assert!(says(&harness, "films, "));
    Ok(())
}

#[test]
fn trashing_the_folder_on_show_goes_up_a_level() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk, trash);
    harness.state_mut().open(&disk.root.join("films/old"));
    harness.run_steps(3);
    ask(&mut harness, Command::Trash);
    click(&mut harness, "Move to Trash");
    assert!(!disk.root.join("films/old").exists());
    assert_eq!(harness.state().folder(), Some(disk.root.join("films")));
    Ok(())
}

#[test]
fn never_moves_what_was_scanned() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk, trash);
    ask(&mut harness, Command::Trash);
    assert!(!says(&harness, "to the Trash?"));
    assert!(says(&harness, "it is the folder that was scanned"));
    Ok(())
}

#[test]
fn leaves_alone_what_has_changed_since_the_scan() -> TestResult {
    let disk = disk()?;
    let films = disk.root.join("films");
    let mut harness = open(&disk, trash);
    ask(&mut harness, Command::SelectNext);
    ask(&mut harness, Command::Trash);
    // While the question waits, a file takes the folder's place.
    fs::remove_dir_all(&films)?;
    fs::write(&films, "something else")?;
    click(&mut harness, "Move to Trash");
    assert!(films.is_file());
    assert!(says(&harness, "has gone or changed since the scan"));

    ask(&mut harness, Command::Trash);
    assert!(!says(&harness, "to the Trash?"));
    Ok(())
}

#[test]
fn a_refusal_from_macos_changes_nothing() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk, |_| Err(io::Error::other("not allowed")));
    ask(&mut harness, Command::SelectNext);
    ask(&mut harness, Command::Trash);
    click(&mut harness, "Move to Trash");
    assert!(says(&harness, "to the Trash: not allowed"));
    assert!(says(&harness, "films, "));
    Ok(())
}

const SHIFT: Modifiers = Modifiers::SHIFT;

fn add(harness: &mut Harness<'_, App>, row: &str, held: Modifiers) {
    harness.get_by_label_contains(row).click_modifiers(held);
    harness.run_steps(3);
}

#[test]
fn several_go_together_after_one_question() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk, trash);
    add(&mut harness, "films, ", Modifiers::NONE);
    add(&mut harness, "note, ", Modifiers::COMMAND);
    assert!(says(&harness, "2 selected"));
    ask(&mut harness, Command::Trash);
    assert!(says(&harness, "Move 2 items to the Trash?"));
    assert!(says(&harness, "in 3 files, when scanned"));
    click(&mut harness, "Move to Trash");
    assert!(!disk.root.join("films").exists());
    assert!(!disk.root.join("note").exists());
    assert!(says(&harness, "Moved 2 items to the Trash"));
    assert!(!says(&harness, "selected"));
    Ok(())
}

#[test]
fn one_that_has_changed_keeps_them_all() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk, trash);
    ask(&mut harness, Command::SelectNext);
    harness.key_press_modifiers(SHIFT, Key::ArrowDown);
    harness.run_steps(3);
    ask(&mut harness, Command::Trash);
    fs::remove_file(disk.root.join("note"))?;
    click(&mut harness, "Move to Trash");
    assert!(disk.root.join("films").exists());
    assert!(says(&harness, "None of the 2 items was moved"));
    Ok(())
}

#[test]
fn what_moved_before_macos_refused_is_off_the_map() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk, |path| match path.ends_with("note") {
        true => Err(io::Error::other("not allowed")),
        false => trash(path),
    });
    add(&mut harness, "films, ", Modifiers::NONE);
    add(&mut harness, "note, ", SHIFT);
    ask(&mut harness, Command::Trash);
    click(&mut harness, "Move to Trash");
    assert!(says(&harness, "to the Trash: not allowed"));
    assert!(!says(&harness, "films, "));
    assert!(says(&harness, "note, "));
    Ok(())
}

#[test]
fn the_menu_keeps_several_selected_unless_it_is_for_another() -> TestResult {
    let disk = disk()?;
    fs::write(disk.root.join("other"), vec![1; 100_000])?;
    let mut harness = open(&disk, trash);
    add(&mut harness, "films, ", Modifiers::NONE);
    add(&mut harness, "note, ", Modifiers::COMMAND);
    harness.get_by_label_contains("note, ").click_secondary();
    harness.run_steps(3);
    assert!(says(&harness, "Copy 2 Paths"));
    click(&mut harness, "Move 2 Items to Trash…");
    assert!(says(&harness, "Move 2 items to the Trash?"));
    click(&mut harness, "Cancel");
    harness.get_by_label_contains("other, ").click_secondary();
    harness.run_steps(3);
    assert!(!says(&harness, "selected"));
    click(&mut harness, "Move to Trash…");
    assert!(says(&harness, "Move “other” to the Trash?"));
    Ok(())
}

#[test]
fn a_run_shrinks_and_grows_from_where_it_started() -> TestResult {
    let disk = disk()?;
    fs::write(disk.root.join("other"), vec![1; 100_000])?;
    let mut harness = open(&disk, trash);
    ask(&mut harness, Command::SelectNext);
    for (command, says_it) in [
        (Command::AddNext, "2 selected"),
        (Command::AddNext, "3 selected"),
        (Command::AddPrevious, "2 selected"),
    ] {
        ask(&mut harness, command);
        assert!(says(&harness, says_it), "{says_it}");
    }
    ask(&mut harness, Command::SelectNext);
    assert!(!says(&harness, "selected"));
    Ok(())
}
