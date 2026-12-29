use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread;

use eframe::egui::accesskit::Toggled;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use midden::app::{App, Mac};
use midden::disk::Drive;
use midden::session::Session;
use midden::tree::{SharedTree, Tree};

/// One folder filling the whole map, holding two files, beside a file too
/// small to draw.
fn films() -> Tree {
    let mut tree = Tree::new("/disk");
    let films = tree.add_folder(tree.top(), "films");
    tree.add_file(films, "long", 3_000_000);
    tree.add_file(films, "short", 1_000_000);
    let top = tree.top();
    tree.add_file(top, "note", 5);
    tree
}

fn harness() -> Harness<'static, App> {
    window(showing(Session::showing(films())))
}

/// A made-up Mac with one drive plugged in.
fn mac(home: &Path) -> Mac {
    Mac {
        drives: || {
            vec![Drive {
                name: "Photos".to_owned(),
                path: "/Volumes/Photos".into(),
                total: 4_000_000_000,
                free: 1_000_000_000,
            }]
        },
        ..Mac::inert(home)
    }
}

fn showing(session: Session) -> App {
    let mut app = App::new(mac(Path::new("/Users/sam")));
    app.show(session);
    app
}

fn window(app: App) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(vec2(600.0, 400.0))
        // Quick enough for two clicks to make a double click.
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.step();
    harness
}

fn point_at(harness: &mut Harness<'_, App>, pos: Pos2) {
    harness.event(Event::PointerMoved(pos));
    harness.step();
    harness.step();
}

fn click(harness: &mut Harness<'_, App>, pos: Pos2) {
    harness.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
}

/// On the title strip of "films", just under the path.
const FILMS_TITLE: Pos2 = pos2(300.0, 66.0);

#[test]
fn double_clicking_a_folder_zooms_in_and_escape_zooms_out() {
    let mut harness = harness();
    click(&mut harness, FILMS_TITLE);
    assert_eq!(harness.state().folder(), Some(PathBuf::from("/disk")));
    click(&mut harness, FILMS_TITLE);
    assert_eq!(harness.state().folder(), Some(PathBuf::from("/disk/films")));

    harness.key_press(Key::Escape);
    harness.step();
    assert_eq!(harness.state().folder(), Some(PathBuf::from("/disk")));
}

#[test]
fn the_buttons_zoom_the_selected_folder() {
    let mut harness = harness();
    click(&mut harness, FILMS_TITLE);
    harness.get_by_label("Zoom In").click();
    harness.step();
    harness.step();
    assert_eq!(harness.state().folder(), Some(PathBuf::from("/disk/films")));

    harness.get_by_label("Zoom Full").click();
    harness.step();
    harness.step();
    assert_eq!(harness.state().folder(), Some(PathBuf::from("/disk")));
}

#[test]
fn pointing_at_a_file_says_what_it_is() {
    let mut harness = harness();
    point_at(&mut harness, pos2(100.0, 200.0));
    assert!(
        harness
            .query_by_label("/disk/films/long  ·  3.0 MB")
            .is_some()
    );
}

#[test]
fn the_map_fills_in_during_a_scan_and_keeps_its_place_when_it_ends() {
    let tree = Arc::new(SharedTree::new(films()));
    let (finish, finished) = mpsc::channel::<()>();
    let scan = thread::spawn(move || {
        // Ends when the test drops its side.
        let _ = finished.recv();
        Ok(Vec::new())
    });
    let mut harness = window(showing(Session::watching(Arc::clone(&tree), scan)));
    let scanning = "Scanning: 3 files, 4.0 MB";
    assert!(harness.query_by_label(scanning).is_some());

    // The map can be zoomed before the scan ends. It is under the blue strip.
    let films_title = FILMS_TITLE + vec2(0.0, 30.0);
    click(&mut harness, films_title);
    click(&mut harness, films_title);
    let films = Some(PathBuf::from("/disk/films"));
    assert_eq!(harness.state().folder(), films);

    // A much bigger file takes over the left of the map within a second or so.
    let middle_left = pos2(100.0, 200.0);
    point_at(&mut harness, middle_left);
    assert!(
        harness
            .query_by_label("/disk/films/long  ·  3.0 MB")
            .is_some()
    );
    {
        let mut tree = tree.lock();
        let top = tree.top();
        let folder = tree.add_folder(top, "other");
        tree.add_file(folder, "elsewhere", 1);
        let films = tree.folder(tree.children(tree.root())[0]);
        if let Some(films) = films {
            tree.add_file(films, "huge", 90_000_000);
        }
    }
    harness.run_steps(60);
    point_at(&mut harness, middle_left);
    assert!(
        harness
            .query_by_label("/disk/films/huge  ·  90.0 MB")
            .is_some()
    );

    assert_eq!(
        rows(
            &harness,
            &["huge, 90.0 MB", "long, 3.0 MB", "short, 1.0 MB"]
        ),
        [0, 1, 2]
    );

    drop(finish);
    while harness.state().is_scanning() {
        thread::yield_now();
        harness.step();
    }
    assert_eq!(harness.state().folder(), films);
}

/// Which row of the list each label is on, counting from the top one given.
fn rows(harness: &Harness<'_, App>, labels: &[&str]) -> Vec<usize> {
    let tops: Vec<f32> = labels
        .iter()
        .map(|label| harness.get_by_label(label).rect().top())
        .collect();
    let above = |top: f32| tops.iter().filter(|&&other| other < top).count();
    tops.iter().map(|&top| above(top)).collect()
}

fn click_row(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.step();
    harness.step();
}

fn is_marked(harness: &Harness<'_, App>, label: &str) -> bool {
    let row = harness.get_by_label(label);
    row.accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn the_list_follows_the_folder_on_show_largest_first() {
    let mut harness = harness();
    assert_eq!(rows(&harness, &["note, 5 bytes", "films, 4.0 MB"]), [1, 0]);
    assert!(harness.query_by_label("long, 3.0 MB").is_none());

    click(&mut harness, FILMS_TITLE);
    click(&mut harness, FILMS_TITLE);
    harness.step();
    assert_eq!(rows(&harness, &["short, 1.0 MB", "long, 3.0 MB"]), [1, 0]);
    assert!(harness.query_by_label("note, 5 bytes").is_none());
}

#[test]
fn clicking_a_row_selects_it_and_double_clicking_a_folder_opens_it() {
    let mut harness = harness();
    click_row(&mut harness, "films, 4.0 MB");
    assert!(is_marked(&harness, "films, 4.0 MB"));
    assert!(!is_marked(&harness, "note, 5 bytes"));
    assert_eq!(harness.state().folder(), Some(PathBuf::from("/disk")));

    click_row(&mut harness, "films, 4.0 MB");
    assert_eq!(harness.state().folder(), Some(PathBuf::from("/disk/films")));
}

#[test]
fn double_clicking_a_file_in_the_list_stays_put() {
    let mut harness = harness();
    click_row(&mut harness, "note, 5 bytes");
    click_row(&mut harness, "note, 5 bytes");
    assert_eq!(harness.state().folder(), Some(PathBuf::from("/disk")));
    assert!(is_marked(&harness, "note, 5 bytes"));
}

#[test]
fn selecting_a_block_marks_the_row_it_is_in() {
    let mut harness = harness();
    // "long", which is inside "films".
    click(&mut harness, pos2(100.0, 200.0));
    harness.step();
    assert!(is_marked(&harness, "films, 4.0 MB"));
}

#[test]
fn selecting_a_block_scrolls_the_list_to_its_row() {
    let mut tree = Tree::new("/disk");
    for number in 0..40 {
        let top = tree.top();
        tree.add_file(top, format!("file {number:02}"), 1_000_000);
    }
    let mut harness = window(showing(Session::showing(tree)));
    assert!(harness.query_by_label("file 00, 1.0 MB").is_some());
    assert!(harness.query_by_label("file 39, 1.0 MB").is_none());

    // Whichever file is at the far corner of the map, it is well down the list.
    click(&mut harness, pos2(320.0, 340.0));
    harness.run_steps(60);
    assert!(harness.query_by_label("file 00, 1.0 MB").is_none());
}

#[test]
fn pointing_at_a_row_says_where_it_is() {
    let mut harness = harness();
    let row = harness.get_by_label("note, 5 bytes").rect().center();
    point_at(&mut harness, row);
    assert!(harness.query_by_label("/disk/note  ·  5 bytes").is_some());
}

#[test]
fn the_list_can_be_hidden() {
    let mut harness = harness();
    click_row(&mut harness, "List");
    harness.run_steps(30);
    assert!(harness.query_by_label("films, 4.0 MB").is_none());
    click_row(&mut harness, "List");
    harness.run_steps(30);
    assert!(harness.query_by_label("films, 4.0 MB").is_some());
}

#[test]
fn says_when_there_are_too_many_files_to_show_them_all() {
    let mut full = Tree::with_limit("/disk", 3);
    let folder = full.add_folder(full.top(), "films");
    full.add_file(folder, "reel", 5_000);
    let tree = Arc::new(SharedTree::new(full));
    let scan = thread::spawn(|| Ok(Vec::new()));
    let mut harness = window(showing(Session::watching(tree, scan)));
    harness.run_steps(10);
    assert!(harness.query_by_label_contains("too many").is_some());
    assert!(harness.query_by_label_contains("films").is_some());
}
