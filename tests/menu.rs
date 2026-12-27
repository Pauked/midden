//! What the menus can ask for, and when.

use std::path::{Path, PathBuf};

use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::disk::MacDisk;
use midden::keys::Command;
use midden::session::Session;
use midden::settings::Store;
use midden::tree::Tree;

fn window(tree: Option<Tree>) -> Harness<'static, App> {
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
    if let Some(tree) = tree {
        app.show(Session::showing(tree));
    }
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    harness
}

fn disk() -> Tree {
    let mut tree = Tree::new("/disk");
    let films = tree.add_folder(tree.top(), "films");
    tree.add_file(films, "reel", 3_000_000);
    tree
}

fn ask(harness: &mut Harness<'_, App>, command: Command) {
    harness.state_mut().ask(command);
    harness.run_steps(3);
}

#[test]
fn a_menu_does_the_same_as_its_shortcut() {
    let mut harness = window(Some(disk()));
    ask(&mut harness, Command::SelectNext);
    ask(&mut harness, Command::OpenSelected);
    let films = Path::new("/disk/films");
    assert_eq!(harness.state().folder().as_deref(), Some(films));
    ask(&mut harness, Command::Up);
    let disk = Path::new("/disk");
    assert_eq!(harness.state().folder().as_deref(), Some(disk));
    ask(&mut harness, Command::ShowDrives);
    assert_eq!(harness.state().folder(), None);
}

#[test]
fn about_shows_the_version() {
    let mut harness = window(None);
    ask(&mut harness, Command::About);
    let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
    assert!(harness.query_by_label(version).is_some());
}

#[test]
fn only_what_would_do_something_is_offered() {
    let needs_map = [
        Command::Refresh,
        Command::Reveal,
        Command::Up,
        Command::ToggleList,
    ];
    let start = window(None);
    assert!(
        !needs_map
            .iter()
            .any(|&command| start.state().offers(command))
    );
    assert!(start.state().offers(Command::ChooseFolder));
    assert!(!start.state().offers(Command::Forward));

    let mut map = window(Some(disk()));
    assert!(needs_map.iter().all(|&command| map.state().offers(command)));

    // Behind the About window, only the window itself can be changed.
    ask(&mut map, Command::About);
    assert!(!map.state().offers(Command::ShowDrives));
    assert!(map.state().offers(Command::CloseWindow));
    ask(&mut map, Command::ShowDrives);
    assert_eq!(map.state().folder().as_deref(), Some(Path::new("/disk")));
}
