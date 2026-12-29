//! The About window's links.

use std::io;
use std::sync::{Mutex, PoisonError};

use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::keys::Command;

fn about(visit: fn(&str) -> io::Result<()>) -> Harness<'static, App> {
    let app = App::new(Mac {
        visit,
        ..Mac::inert("/Users/sam")
    });
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.state_mut().ask(Command::About);
    harness.run_steps(3);
    harness
}

fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(3);
}

#[test]
fn its_links_open_in_the_browser_and_it_stays_open() {
    static VISITED: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let visited = || VISITED.lock().unwrap_or_else(PoisonError::into_inner);
    let mut harness = about(|page| {
        let mut visited = VISITED.lock().unwrap_or_else(PoisonError::into_inner);
        visited.push(page.to_owned());
        Ok(())
    });
    click(&mut harness, "paulhealey.io/projects/midden");
    click(&mut harness, "github.com/Pauked/midden");
    let pages = [
        "https://paulhealey.io/projects/midden/",
        "https://github.com/Pauked/midden",
    ];
    assert_eq!(*visited(), pages);
    assert!(harness.query_by_label("Made by Paul Healey.").is_some());
}

#[test]
fn says_so_when_a_page_cannot_be_opened() {
    let mut harness = about(|_| Err(io::Error::other("no browser")));
    click(&mut harness, "github.com/Pauked/midden");
    let problem = "can't open https://github.com/Pauked/midden: no browser";
    assert!(harness.query_by_label_contains(problem).is_some());
    assert!(harness.query_by_label("Made by Paul Healey.").is_none());
}
