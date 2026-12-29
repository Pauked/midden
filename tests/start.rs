//! Choosing what to look at, through the window.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::disk::Drive;
use midden::session::Session;
use midden::settings::{Settings, Store};
use midden::tree::Tree;
use tempfile::{TempDir, tempdir};

type TestResult = Result<(), Box<dyn Error>>;

const GO_TO_FOLDER: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

fn photos() -> Drive {
    Drive {
        name: "Photos".to_owned(),
        path: "/Volumes/Photos".into(),
        total: 4_000_000_000,
        free: 1_000_000_000,
    }
}

fn mac(home: &Path, store: Store) -> Mac {
    Mac {
        store,
        drives: || vec![photos()],
        ..Mac::inert(home)
    }
}

fn window(app: App) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    harness
}

/// A home folder with `Documents/taxes`, `Downloads` and a file in each.
fn home() -> Result<(TempDir, PathBuf), Box<dyn Error>> {
    let folder = tempdir()?;
    let home = folder.path().canonicalize()?;
    fs::create_dir_all(home.join("Documents/taxes"))?;
    fs::create_dir(home.join("Downloads"))?;
    fs::write(home.join("Documents/taxes/2020"), vec![1; 10_000])?;
    fs::write(home.join("Downloads/file"), vec![1; 10_000])?;
    Ok((folder, home))
}

fn type_in(harness: &mut Harness<'_, App>, text: &str) {
    harness.get_by_role(Role::TextInput).type_text(text);
    // The names come from the disk, in the background.
    for _ in 0..20 {
        harness.step();
        thread::sleep(Duration::from_millis(5));
    }
}

fn press(harness: &mut Harness<'_, App>, key: Key) {
    harness.key_press(key);
    harness.run_steps(3);
}

fn wait_for_scan(harness: &mut Harness<'_, App>) {
    while harness.state().is_scanning() {
        thread::yield_now();
        harness.step();
    }
    harness.run_steps(2);
}

fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(3);
}

#[test]
fn starts_with_the_drives_and_scans_nothing() {
    let harness = window(App::new(mac(Path::new("/Users/sam"), Store::default())));
    assert!(
        harness
            .query_by_label("Photos, 1.0 GB free of 4.0 GB")
            .is_some()
    );
    assert_eq!(harness.state().folder(), None);
    assert!(!harness.state().is_scanning());
}

#[test]
fn typing_part_of_a_name_and_pressing_return_goes_there() -> TestResult {
    let (_folder, home) = home()?;
    let mut harness = window(App::new(mac(&home, Store::default())));
    type_in(&mut harness, "doc");
    assert!(harness.query_by_label("~/Documents").is_some());
    assert!(harness.query_by_label("~/Downloads").is_none());

    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().folder(), Some(home.join("Documents")));
    Ok(())
}

#[test]
fn tab_finishes_a_name_and_the_arrows_pick_another() -> TestResult {
    let (_folder, home) = home()?;
    let mut harness = window(App::new(mac(&home, Store::default())));
    type_in(&mut harness, "~/Do");
    press(&mut harness, Key::ArrowDown);
    press(&mut harness, Key::ArrowUp);
    press(&mut harness, Key::Tab);
    type_in(&mut harness, "ta");
    assert!(harness.query_by_label("~/Documents/taxes").is_some());
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().folder(), Some(home.join("Documents/taxes")));
    Ok(())
}

#[test]
fn a_finished_path_means_the_folder_itself() -> TestResult {
    let (_folder, home) = home()?;
    let mut harness = window(App::new(mac(&home, Store::default())));
    type_in(&mut harness, "~/Documents/");
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().folder(), Some(home.join("Documents")));
    Ok(())
}

#[test]
fn a_folder_that_is_not_there_says_so() {
    let mut harness = window(App::new(mac(Path::new("/Users/sam"), Store::default())));
    type_in(&mut harness, "/nowhere/at all");
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().folder(), None);
    assert!(
        harness
            .query_by_label_contains("can't open /nowhere/at all")
            .is_some()
    );
}

#[test]
fn going_to_a_folder_in_the_scan_does_not_scan_again() -> TestResult {
    let (_folder, home) = home()?;
    let mut app = App::new(mac(Path::new("/Users/sam"), Store::default()));
    app.open(&home);
    let mut harness = window(app);
    wait_for_scan(&mut harness);

    harness.key_press_modifiers(GO_TO_FOLDER, Key::G);
    harness.run_steps(3);
    type_in(&mut harness, "tax");
    press(&mut harness, Key::Enter);
    assert!(!harness.state().is_scanning());
    assert_eq!(harness.state().folder(), Some(home.join("Documents/taxes")));
    // Still inside the bigger scan, so there is somewhere to go up to.
    press(&mut harness, Key::Escape);
    assert_eq!(harness.state().folder(), Some(home.join("Documents")));
    Ok(())
}

#[test]
fn keys_typed_in_the_box_do_not_move_the_map() -> TestResult {
    let (_folder, home) = home()?;
    let mut app = App::new(mac(Path::new("/Users/sam"), Store::default()));
    app.open(&home);
    let mut harness = window(app);
    wait_for_scan(&mut harness);
    harness.state_mut().open(&home.join("Downloads"));

    harness.key_press_modifiers(GO_TO_FOLDER, Key::G);
    harness.run_steps(3);
    type_in(&mut harness, "x");
    press(&mut harness, Key::Backspace);
    press(&mut harness, Key::Escape);
    assert!(harness.query_by_role(Role::TextInput).is_none());
    assert_eq!(harness.state().folder(), Some(home.join("Downloads")));
    Ok(())
}

#[test]
fn a_favourite_is_kept_for_next_time_and_can_be_removed() -> TestResult {
    let (_folder, home) = home()?;
    let settings = home.join("settings.toml");
    let mut app = App::new(mac(&home, Store::new(settings.clone())));
    app.show(Session::showing(Tree::new(home.join("Documents"))));
    let mut harness = window(app);
    click(&mut harness, "Favourite");
    drop(harness);

    let mut harness = window(App::new(mac(&home, Store::new(settings.clone()))));
    click(&mut harness, "~/Documents");
    assert_eq!(harness.state().folder(), Some(home.join("Documents")));
    click(&mut harness, "Open");
    click(&mut harness, "Remove");
    drop(harness);
    let saved = Store::new(settings).load()?;
    assert!(saved.favourites.is_empty());
    Ok(())
}

#[test]
fn a_favourite_on_an_unplugged_drive_stays_but_cannot_be_opened() -> TestResult {
    let (_folder, home) = home()?;
    let store = Store::new(home.join("settings.toml"));
    let mut settings = Settings::default();
    settings.toggle_favourite(Path::new("/Volumes/Music/albums"));
    store.save(&settings)?;
    let mut harness = window(App::new(mac(&home, store)));
    click(&mut harness, "/Volumes/Music/albums");
    assert_eq!(harness.state().folder(), None);
    assert!(harness.query_by_label_contains("can't open").is_none());
    assert_eq!(harness.state().settings(), &settings);
    Ok(())
}

#[test]
fn the_window_keeps_the_same_list_width_every_time() -> TestResult {
    let (_folder, home) = home()?;
    let store = Store::new(home.join("settings.toml"));
    let settings = Settings {
        list_width: 300,
        ..Settings::default()
    };
    store.save(&settings)?;
    let mut app = App::new(mac(&home, store));
    app.show(Session::showing(Tree::new("/disk")));
    let mut harness = window(app);
    harness.run_steps(10);
    assert_eq!(harness.state().settings().list_width, 300);
    Ok(())
}

/// A scan of the main disk holds an empty folder where each other drive is.
#[test]
fn a_folder_on_another_drive_gets_its_own_scan() {
    let mut tree = Tree::new("/");
    tree.add_folder(tree.top(), "dev");
    tree.add_folder(tree.top(), "Users");
    let mut app = App::new(mac(Path::new("/Users/sam"), Store::default()));
    app.show(Session::showing(tree));

    app.open(Path::new("/Users"));
    assert!(!app.is_scanning(), "the same drive, by another way in");
    assert_eq!(app.folder(), Some(PathBuf::from("/Users")));
    app.open(Path::new("/dev"));
    assert!(app.is_scanning());
    assert_eq!(app.folder(), Some(PathBuf::from("/dev")));
}

#[test]
fn the_open_shortcut_shows_the_drives_as_the_button_does() {
    let mut app = App::new(mac(Path::new("/Users/sam"), Store::default()));
    app.show(Session::showing(Tree::new("/disk")));
    let mut harness = window(app);
    assert!(harness.query_by_label_contains("Photos,").is_none());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::O);
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("Photos,").is_some());
}

fn focused(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label_contains(label).is_focused()
}

#[test]
fn down_from_an_empty_box_goes_through_the_drives_and_return_opens_one() -> TestResult {
    let (_folder, home) = home()?;
    let documents = home.join("Documents");
    let folder = tempdir()?;
    let store = Store::new(folder.path().join("settings.toml"));
    store.save(&Settings {
        favourites: vec![documents.clone()],
        ..Settings::default()
    })?;
    let mut harness = window(App::new(mac(&home, store)));
    press(&mut harness, Key::ArrowDown);
    assert!(focused(&harness, "Photos,"));
    press(&mut harness, Key::ArrowUp);
    assert!(!focused(&harness, "Photos,"), "back in the box");
    press(&mut harness, Key::ArrowDown);
    press(&mut harness, Key::ArrowDown);
    assert!(focused(&harness, "~/Documents"));
    press(&mut harness, Key::ArrowDown);
    assert!(focused(&harness, "~/Documents"), "it is the last");
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().folder(), Some(documents));
    Ok(())
}

#[test]
fn tab_leaves_an_empty_box_for_the_buttons_and_drives() {
    let mut harness = window(App::new(mac(Path::new("/Users/sam"), Store::default())));
    press(&mut harness, Key::Tab);
    assert!(focused(&harness, "Choose Folder…"));
    for _ in ["Scan History", "About", "Shortcuts", "Help", "Photos"] {
        press(&mut harness, Key::Tab);
    }
    assert!(focused(&harness, "Photos,"));
}
