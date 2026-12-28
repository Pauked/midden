//! The order of the list.

use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::session::Session;
use midden::settings::Settings;
use midden::sort::Sort;
use midden::tree::Tree;

const NAMES: [&str; 4] = ["Zebra", "apple", "clip 10", "clip 2"];

/// In the order of `NAMES`, largest first.
fn window() -> Harness<'static, App> {
    let mut tree = Tree::new("/disk");
    for (name, size) in NAMES.into_iter().zip([4, 3, 2, 1]) {
        tree.add_file(tree.top(), name, size * 1_000_000);
    }
    tree.sort();
    let mut app = App::new(Mac::inert("/Users/sam"));
    app.show(Session::showing(tree));
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    harness
}

/// From the top of the list to the bottom.
fn listed(harness: &Harness<'_, App>) -> Vec<&'static str> {
    let top = |name: &str| {
        let label = format!("{name}, ");
        harness.get_by_label_contains(&label).rect().top()
    };
    let mut names = NAMES.to_vec();
    names.sort_by(|a, b| top(a).total_cmp(&top(b)));
    names
}

fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(3);
}

#[test]
fn a_heading_sorts_and_a_second_click_turns_it_round() {
    let mut harness = window();
    assert_eq!(listed(&harness), NAMES);
    click(&mut harness, "Sort by name");
    assert_eq!(listed(&harness), ["apple", "clip 2", "clip 10", "Zebra"]);
    click(&mut harness, "Sort by name");
    assert_eq!(listed(&harness), ["Zebra", "clip 10", "clip 2", "apple"]);
    click(&mut harness, "Sort by size");
    assert_eq!(listed(&harness), NAMES);
    click(&mut harness, "Sort by size");
    assert_eq!(listed(&harness), ["clip 2", "clip 10", "apple", "Zebra"]);
    assert_eq!(harness.state().settings().sort, Sort::SmallestFirst);
}

#[test]
fn the_arrows_go_in_the_order_shown() {
    let mut harness = window();
    click(&mut harness, "Sort by name");
    for _ in 0..2 {
        harness.key_press_modifiers(Modifiers::NONE, Key::ArrowDown);
        harness.run_steps(3);
    }
    let status = harness.query_by_label("/disk/clip 2  ·  1.0 MB");
    assert!(status.is_some());
}

#[test]
fn the_biggest_files_can_go_by_name_too() {
    let mut harness = window();
    click(&mut harness, "Biggest Files");
    click(&mut harness, "Sort by name");
    assert_eq!(listed(&harness), ["apple", "clip 2", "clip 10", "Zebra"]);
}

#[test]
fn settings_from_before_there_was_an_order_still_load() -> Result<(), toml::de::Error> {
    let settings: Settings = toml::from_str("shows_list = false")?;
    assert_eq!(settings.sort, Sort::LargestFirst);
    Ok(())
}
