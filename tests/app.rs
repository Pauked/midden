use std::path::PathBuf;

use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::App;
use midden::scan::Scan;
use midden::tree::TreeBuilder;

/// One folder filling the whole map, holding two files.
fn harness() -> Harness<'static, App> {
    let mut builder = TreeBuilder::new("/disk");
    let films = builder.add_folder(builder.root(), "films");
    builder.add_file(films, "long", 3_000_000);
    builder.add_file(films, "short", 1_000_000);
    let scan = Scan {
        tree: builder.finish(),
        files: 2,
        unreadable: Vec::new(),
    };
    let mut harness = Harness::builder()
        .with_size(vec2(600.0, 400.0))
        // Quick enough for two clicks to make a double click.
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), App::showing(scan));
    harness.step();
    harness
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

/// On the title strip of "films", just under the buttons.
const FILMS_TITLE: Pos2 = pos2(300.0, 34.0);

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
    harness.event(Event::PointerMoved(pos2(100.0, 200.0)));
    harness.step();
    harness.step();
    assert!(
        harness
            .query_by_label("/disk/films/long  ·  3.0 MB")
            .is_some()
    );
}
