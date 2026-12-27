//! Getting about with the keyboard and the trackpad.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::thread;

use eframe::egui::accesskit::{Role, Toggled};
use eframe::egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, Vec2, ViewportCommand,
    vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::disk::MacDisk;
use midden::session::Session;
use midden::settings::{Settings, Store};
use midden::tree::Tree;
use tempfile::tempdir;

const SHIFT_COMMAND: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

fn mac(store: Store) -> Mac {
    Mac {
        home: PathBuf::from("/Users/sam"),
        store,
        scans: Cache::default(),
        disk: &MacDisk,
        drives: Vec::new,
        choose_folder: || None,
        reveal: |_| Ok(()),
        trash: |_| Ok(()),
        log: None,
    }
}

/// `/disk` holds `films/old/reel` and, smaller, `music/song`.
fn disk() -> Tree {
    let mut tree = Tree::new("/disk");
    let films = tree.add_folder(tree.top(), "films");
    let old = tree.add_folder(films, "old");
    tree.add_file(old, "reel", 3_000_000);
    let music = tree.add_folder(tree.top(), "music");
    tree.add_file(music, "song", 1_000_000);
    tree
}

fn window(app: App) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    harness
}

fn harness() -> Harness<'static, App> {
    let mut app = App::new(mac(Store::default()));
    app.show(Session::showing(disk()));
    window(app)
}

fn press(harness: &mut Harness<'_, App>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run_steps(3);
}

fn type_keys(harness: &mut Harness<'_, App>, keys: &[Key]) {
    for &key in keys {
        press(harness, Modifiers::NONE, key);
    }
}

fn is_at(harness: &Harness<'_, App>, path: &str) -> bool {
    harness.state().folder().as_deref() == Some(Path::new(path))
}

fn is_marked(harness: &Harness<'_, App>, label: &str) -> bool {
    let row = harness.get_by_label(label);
    row.accesskit_node().toggled() == Some(Toggled::True)
}

/// Two fingers across the trackpad, then the glide that macOS adds.
fn swipe(harness: &mut Harness<'_, App>, step: Vec2) {
    let mut scroll = |phase, source, delta| {
        harness.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta,
            phase,
            source,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    };
    scroll(TouchPhase::Start, MouseWheelSource::Trackpad, Vec2::ZERO);
    for _ in 0..10 {
        scroll(TouchPhase::Move, MouseWheelSource::Trackpad, step);
    }
    scroll(TouchPhase::End, MouseWheelSource::Trackpad, Vec2::ZERO);
    for _ in 0..10 {
        scroll(TouchPhase::Move, MouseWheelSource::Momentum, step);
    }
    harness.run_steps(3);
}

const RIGHT: Vec2 = vec2(20.0, 1.0);
const LEFT: Vec2 = vec2(-20.0, 1.0);

#[test]
fn the_arrows_move_through_the_list_and_in_and_out_of_folders() {
    let mut harness = harness();
    type_keys(&mut harness, &[Key::ArrowDown]);
    assert!(is_marked(&harness, "films, 3.0 MB"));
    // Stops at the end.
    type_keys(&mut harness, &[Key::ArrowDown, Key::ArrowDown]);
    assert!(is_marked(&harness, "music, 1.0 MB"));
    type_keys(&mut harness, &[Key::ArrowUp, Key::ArrowRight]);
    assert!(is_at(&harness, "/disk/films"));
    type_keys(&mut harness, &[Key::ArrowDown, Key::Enter]);
    assert!(is_at(&harness, "/disk/films/old"));
    // A file can't be opened.
    type_keys(&mut harness, &[Key::ArrowDown, Key::Enter]);
    assert!(is_at(&harness, "/disk/films/old"));

    // Going up marks where you were, so the arrows carry on from there.
    type_keys(&mut harness, &[Key::ArrowLeft]);
    assert!(is_marked(&harness, "old, 3.0 MB"));
    type_keys(
        &mut harness,
        &[Key::ArrowLeft, Key::ArrowDown, Key::ArrowRight],
    );
    assert!(is_at(&harness, "/disk/music"));
}

#[test]
fn the_arrows_carry_on_from_a_clicked_row_even_with_the_list_hidden() {
    let mut harness = harness();
    harness.get_by_label("films, 3.0 MB").click();
    harness.run_steps(3);
    press(&mut harness, Modifiers::COMMAND, Key::L);
    assert!(!harness.state().settings().shows_list);
    type_keys(&mut harness, &[Key::ArrowDown, Key::Enter]);
    assert!(is_at(&harness, "/disk/music"));
}

#[test]
fn the_finder_shortcuts_go_up_down_and_back() {
    let mut harness = harness();
    type_keys(&mut harness, &[Key::ArrowDown]);
    press(&mut harness, Modifiers::COMMAND, Key::ArrowDown);
    type_keys(&mut harness, &[Key::ArrowDown]);
    press(&mut harness, Modifiers::COMMAND, Key::ArrowDown);
    assert!(is_at(&harness, "/disk/films/old"));

    press(&mut harness, SHIFT_COMMAND, Key::ArrowUp);
    assert!(is_at(&harness, "/disk"));
    press(&mut harness, Modifiers::COMMAND, Key::OpenBracket);
    assert!(is_at(&harness, "/disk/films/old"));
    press(&mut harness, Modifiers::COMMAND, Key::OpenBracket);
    assert!(is_at(&harness, "/disk/films"));
    press(&mut harness, Modifiers::COMMAND, Key::CloseBracket);
    assert!(is_at(&harness, "/disk/films/old"));
    press(&mut harness, Modifiers::COMMAND, Key::ArrowUp);
    assert!(is_at(&harness, "/disk/films"));
}

#[test]
fn one_swipe_goes_back_once_and_the_other_way_goes_forward() {
    let mut harness = harness();
    let open_first = [Key::ArrowDown, Key::Enter];
    type_keys(&mut harness, &open_first);
    type_keys(&mut harness, &open_first);
    assert!(is_at(&harness, "/disk/films/old"));

    swipe(&mut harness, RIGHT);
    assert!(is_at(&harness, "/disk/films"));
    swipe(&mut harness, RIGHT);
    assert!(is_at(&harness, "/disk"));
    swipe(&mut harness, LEFT);
    assert!(is_at(&harness, "/disk/films"));
}

#[test]
fn scrolling_or_a_small_slip_is_not_a_swipe() {
    let mut harness = harness();
    type_keys(&mut harness, &[Key::ArrowDown, Key::Enter]);
    for step in [vec2(8.0, 20.0), vec2(2.0, 0.0)] {
        swipe(&mut harness, step);
        assert!(is_at(&harness, "/disk/films"), "{step:?}");
    }
}

#[test]
fn back_from_where_the_scan_began_is_the_start_screen() {
    let mut harness = harness();
    swipe(&mut harness, RIGHT);
    assert_eq!(harness.state().folder(), None);
    swipe(&mut harness, LEFT);
    assert!(is_at(&harness, "/disk"));
    press(&mut harness, SHIFT_COMMAND, Key::C);
    assert_eq!(harness.state().folder(), None);
}

#[test]
fn command_and_a_number_opens_a_favourite() -> Result<(), Box<dyn Error>> {
    let folder = tempdir()?;
    let home = folder.path().canonicalize()?;
    let (first, second) = (home.join("first"), home.join("second"));
    std::fs::create_dir(&first)?;
    std::fs::create_dir(&second)?;
    let store = Store::new(home.join("settings.toml"));
    store.save(&Settings {
        favourites: vec![first, second.clone()],
        ..Settings::default()
    })?;
    let mut harness = window(App::new(mac(store)));
    press(&mut harness, Modifiers::COMMAND, Key::Num2);
    while harness.state().is_scanning() {
        thread::yield_now();
        harness.step();
    }
    assert_eq!(harness.state().folder(), Some(second));
    // There is no ninth.
    press(&mut harness, Modifiers::COMMAND, Key::Num9);
    assert!(harness.state().folder().is_some());
    press(&mut harness, Modifiers::COMMAND, Key::D);
    assert_eq!(harness.state().settings().favourites.len(), 1);
    Ok(())
}

#[test]
fn about_shows_the_version_and_the_keys_and_takes_the_keyboard() {
    let mut harness = harness();
    press(&mut harness, Modifiers::COMMAND, Key::Slash);
    let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
    assert!(harness.query_by_label(&version).is_some());
    assert!(harness.query_by_label_contains("Built ").is_some());
    assert!(harness.query_by_label("Go to a folder by name").is_some());

    type_keys(&mut harness, &[Key::ArrowDown, Key::ArrowRight]);
    assert!(is_at(&harness, "/disk"));
    type_keys(&mut harness, &[Key::Escape]);
    assert!(harness.query_by_label(&version).is_none());
}

#[test]
fn about_opens_from_the_start_screen_too() {
    let mut harness = window(App::new(mac(Store::default())));
    harness.get_by_label("About").click();
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("Built ").is_some());
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("Built ").is_none());
    assert!(harness.query_by_role(Role::TextInput).is_some());
}

/// What the last step asked the Mac to do with the window.
fn asked(harness: &Harness<'_, App>) -> Vec<ViewportCommand> {
    let windows = harness.output().viewport_output.values();
    windows
        .flat_map(|window| window.commands.clone())
        .filter(|command| {
            matches!(
                command,
                ViewportCommand::Fullscreen(_)
                    | ViewportCommand::Minimized(_)
                    | ViewportCommand::Close
            )
        })
        .collect()
}

#[test]
fn the_window_keys_work_even_with_something_in_front() {
    let control_command = Modifiers::COMMAND | Modifiers::MAC_CMD | Modifiers::CTRL;
    let mut harness = harness();
    for _ in 0..2 {
        for (modifiers, key, expected) in [
            (control_command, Key::F, ViewportCommand::Fullscreen(true)),
            (Modifiers::COMMAND, Key::M, ViewportCommand::Minimized(true)),
            (Modifiers::COMMAND, Key::W, ViewportCommand::Close),
        ] {
            // Only the press: letting go is a step of its own.
            harness.event(Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            });
            harness.step();
            assert_eq!(asked(&harness), [expected]);
        }
        // And again behind the About window.
        press(&mut harness, Modifiers::COMMAND, Key::Slash);
    }
}

#[test]
fn a_question_mark_shows_the_shortcuts_except_while_typing() {
    let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
    let mut map = harness();
    press(&mut map, Modifiers::SHIFT, Key::Questionmark);
    assert!(map.query_by_label(version).is_some());
    press(&mut map, Modifiers::NONE, Key::Escape);
    assert!(map.query_by_label(version).is_none());

    // The start screen's box is there to be typed in.
    let mut start = window(App::new(mac(Store::default())));
    press(&mut start, Modifiers::SHIFT, Key::Questionmark);
    assert!(start.query_by_label(version).is_none());
}

#[test]
fn in_a_narrow_window_the_buttons_still_fit_and_work() {
    let mut harness = harness();
    harness.set_size(vec2(460.0, 400.0));
    harness.run_steps(3);
    let favourite = harness.get_by_label("Favourite").rect();
    let settings = harness.get_by_label("Settings").rect();
    assert!(favourite.right() < settings.left());
    assert!(harness.get_by_label("About").rect().right() <= 460.0);
    type_keys(&mut harness, &[Key::ArrowDown]);
    harness.get_by_label("Zoom In").click();
    harness.run_steps(3);
    assert!(is_at(&harness, "/disk/films"));
}
