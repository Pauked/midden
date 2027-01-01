//! The invented Mac for screenshots, which must never show anything real.

use std::collections::HashSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use eframe::egui::{Color32, Event, Key, Modifiers, Shape, accesskit::Toggled, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use midden::app::App;
use midden::banner;
use midden::cache::Cache;
use midden::config::{Config, Environment};
use midden::demo::{self, DemoDisk};
use midden::disk::Disk;
use midden::keys::Command;
use midden::tree::{SharedTree, Tree};
use tempfile::{TempDir, tempdir};

type TestResult = Result<(), Box<dyn Error>>;

fn window(folder: &TempDir) -> Result<Harness<'static, App>, Box<dyn Error>> {
    let app = App::new(demo::mac(folder.path())?);
    let mut harness = Harness::builder()
        .with_size(vec2(1100.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    Ok(harness)
}

fn wait(harness: &mut Harness<'_, App>) {
    while harness.state().is_busy() {
        thread::sleep(Duration::from_millis(5));
        harness.step();
    }
    harness.run_steps(3);
}

/// Whether anything on screen is filled with this colour.
fn has_colour(harness: &Harness<'_, App>, colour: Color32) -> bool {
    let shapes = &harness.output().shapes;
    let is_filled = |shape: &Shape| matches!(shape, Shape::Rect(rect) if rect.fill == colour);
    shapes.iter().any(|clipped| is_filled(&clipped.shape))
}

fn scan(root: &str) -> Result<Tree, Box<dyn Error>> {
    let tree = SharedTree::new(Tree::new(root));
    DemoDisk.scan(Path::new(root), &tree)?;
    let scanned = std::mem::replace(&mut *tree.lock(), Tree::new(""));
    Ok(scanned)
}

#[test]
fn opens_a_saved_scan_and_refreshes_it_on_the_demo_date() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    assert_eq!(harness.state().title(), "Macintosh HD – midden");
    let text = "Showing a saved scan from 31 October, 09:05. Click to refresh.";
    assert!(has_colour(&harness, banner::OLD));
    harness.get_by_label(text).click();
    harness.run_steps(3);
    // It changes colour until the new scan is there.
    let refreshing = "Still showing the scan from 31 October, 09:05";
    assert!(harness.query_by_label_contains(refreshing).is_some());
    assert!(has_colour(&harness, banner::WORKING));
    assert!(!has_colour(&harness, banner::OLD));
    wait(&mut harness);
    assert!(!has_colour(&harness, banner::WORKING));
    assert!(
        harness
            .query_by_label_contains("Click to refresh")
            .is_none()
    );
    let date = "scanned 2 November, 14:32";
    assert!(harness.query_by_label(date).is_some());
    Ok(())
}

#[test]
fn real_folders_cannot_be_opened_listed_or_revealed() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    assert!(folder.path().is_dir());
    harness.state_mut().open(folder.path());
    harness.run_steps(3);
    assert_eq!(harness.state().folder(), None);
    assert!(
        harness
            .query_by_label_contains("isn't on the demo disk")
            .is_some()
    );
    assert!(DemoDisk.folders_in(folder.path()).is_empty());

    harness.state_mut().open(Path::new("/Users/alex"));
    wait(&mut harness);
    let reveal = Modifiers::COMMAND | Modifiers::SHIFT;
    harness.key_press_modifiers(reveal, Key::R);
    harness.run_steps(3);
    let refusal = "the demo never opens the Finder";
    assert!(harness.query_by_label_contains(refusal).is_some());
    Ok(())
}

#[test]
fn every_scan_finds_the_same_things() -> TestResult {
    let sizes = |tree: &Tree| -> Vec<_> {
        tree.nodes()
            .map(|node| (tree.path(node), tree.size(node)))
            .collect()
    };
    let (first, second) = (scan("/Users/alex")?, scan("/Users/alex")?);
    assert!(first.files() > 1000);
    assert_eq!(sizes(&first), sizes(&second));
    Ok(())
}

#[test]
fn files_of_one_kind_differ_in_size() -> TestResult {
    let tree = scan("/Users/alex/Virtual Machines/Linux.vm")?;
    let sizes = tree
        .children(tree.root())
        .iter()
        .map(|&node| tree.size(node));
    let different: HashSet<u64> = sizes.collect();
    assert!(different.len() > 12, "only {} sizes", different.len());
    Ok(())
}

#[test]
fn drives_are_as_full_as_the_scan_says_but_for_the_hidden_part() -> TestResult {
    for drive in demo::drives() {
        let tree = scan(drive.path.to_str().ok_or("not text")?)?;
        let used = drive.total - drive.free;
        let hidden = used - tree.size(tree.root());
        let is_main = drive.path == Path::new("/");
        assert_eq!(hidden, if is_main { demo::NOT_IN_SCAN } else { 0 });
    }
    Ok(())
}

#[test]
fn the_config_file_picks_the_demo_and_rejects_anything_else() -> TestResult {
    let folder = tempdir()?;
    let file = folder.path().join("midden.toml");
    let environment = |text: &str| -> Result<Environment, Box<dyn Error>> {
        fs::write(&file, text)?;
        Ok(Config::load(&file)?.environment)
    };
    assert_eq!(environment("environment = \"demo\"")?, Environment::Demo);
    assert_eq!(environment("")?, Environment::Prod);
    assert!(environment("environment = \"dmeo\"").is_err());
    assert!(environment("enviroment = \"demo\"").is_err());
    Ok(())
}

/// Whether pointing anywhere on the map says this at the bottom.
fn can_point_at(harness: &mut Harness<'_, App>, text: &str) -> bool {
    let places = (0..20).flat_map(|x| (0..10).map(move |y| (x, y)));
    places.into_iter().any(|(x, y)| {
        let place = pos2(20.0 + x as f32 * 40.0, 100.0 + y as f32 * 55.0);
        harness.event(Event::PointerMoved(place));
        harness.run_steps(2);
        harness.query_by_label_contains(text).is_some()
    })
}

#[test]
fn a_whole_disk_shows_its_free_space_and_what_the_scan_missed() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    let missed = "24.0 GB not in this scan";
    assert!(harness.query_by_label_contains(missed).is_some());
    assert!(can_point_at(&mut harness, "Free space"));
    assert!(can_point_at(&mut harness, "Not in this scan"));

    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(3);
    assert!(!can_point_at(&mut harness, "Free space"));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(3);

    // It belongs to the disk, not to a folder on it.
    assert!(harness.state().offers(Command::ToggleWholeDisk));
    harness.state_mut().open(Path::new("/Users"));
    wait(&mut harness);
    assert!(!harness.state().offers(Command::ToggleWholeDisk));
    assert!(!can_point_at(&mut harness, "Free space"));
    Ok(())
}

#[test]
fn resting_on_something_says_more_about_it() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/Users/alex"));
    wait(&mut harness);
    let place = harness.get_by_label_contains("Developer, ").rect().center();
    harness.event(Event::PointerMoved(place));
    harness.run_steps(60);
    let share = "63.1 GB, 10% of alex";
    assert!(harness.query_by_label(share).is_some());
    assert!(
        harness
            .query_by_label_contains("Newest file changed")
            .is_some()
    );
    Ok(())
}

#[test]
fn the_colours_can_be_changed_and_are_explained() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/Users/alex"));
    wait(&mut harness);
    assert!(harness.query_by_label("Video").is_none());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    harness.run_steps(3);
    assert!(harness.query_by_label("1 TB or more").is_some());

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    harness.run_steps(3);
    harness.get_by_label("Kind").click();
    harness.run_steps(3);
    harness.get_by_label("Close").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Video").is_some());
    Ok(())
}

#[test]
fn saved_scans_can_be_cleared() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    let scans = Cache::new(folder.path().join("scans"));
    assert_eq!(scans.usage().0, 1);
    harness.state_mut().ask(Command::Settings);
    harness.run_steps(3);
    harness.get_by_label("Clear Saved Scans").click();
    harness.run_steps(3);
    assert_eq!(scans.usage(), (0, 0));
    assert!(harness.query_by_label("None").is_some());
    Ok(())
}

#[test]
fn what_is_moved_to_the_trash_is_still_in_use() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/Users/alex/Developer"));
    wait(&mut harness);
    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    harness
        .state_mut()
        .open(Path::new("/Users/alex/Developer/lantern"));
    harness.run_steps(3);
    harness.state_mut().ask(Command::Trash);
    harness.run_steps(3);
    harness.get_by_label("Move to Trash").click();
    wait(&mut harness);
    harness.state_mut().ask(Command::Top);
    harness.run_steps(3);
    assert!(can_point_at(&mut harness, "Moved to the Trash  ·  24.9 GB"));
    assert!(can_point_at(&mut harness, "Not in this scan  ·  24.0 GB"));
    Ok(())
}

#[test]
fn it_can_be_light_or_dark_whatever_the_mac_is() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    for (name, is_dark) in [("Light", false), ("Dark", true)] {
        harness.state_mut().ask(Command::Settings);
        harness.run_steps(3);
        harness.get_by_label(name).click();
        harness.run_steps(3);
        assert_eq!(harness.ctx.global_style().visuals.dark_mode, is_dark);
        harness.get_by_label("Close").click();
        harness.run_steps(3);
    }
    Ok(())
}

#[test]
fn the_arrows_go_through_the_files_even_after_tab() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    for _ in 0..3 {
        harness.key_press(Key::Tab);
        harness.run_steps(3);
    }
    assert!(harness.ctx.memory(|memory| memory.focused().is_some()));
    // Users, with alex in it.
    for key in [
        Key::ArrowDown,
        Key::ArrowRight,
        Key::ArrowDown,
        Key::ArrowRight,
    ] {
        harness.key_press(key);
        harness.run_steps(3);
        assert!(harness.ctx.memory(|memory| memory.focused().is_none()));
    }
    assert_eq!(harness.state().folder(), Some("/Users/alex".into()));
    Ok(())
}

#[test]
fn with_no_list_the_arrows_go_from_block_to_block() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    harness.state_mut().ask(Command::ToggleList);
    harness.run_steps(3);
    let mut press = |key| {
        harness.key_press(key);
        harness.run_steps(3);
        harness.state().folder()
    };
    // The largest first, then what is to the right of it and back.
    press(Key::ArrowRight);
    press(Key::ArrowRight);
    press(Key::ArrowLeft);
    assert_eq!(press(Key::Enter), Some("/Users".into()));
    assert_eq!(press(Key::Escape), Some("/".into()));
    press(Key::ArrowRight);
    assert_ne!(press(Key::Enter), Some("/Users".into()));
    Ok(())
}

#[test]
fn says_how_much_of_the_drive_is_free_at_every_level() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    for (path, free) in [("/", "336 GB"), ("/Users/alex", "336 GB")] {
        harness.state_mut().open(Path::new(path));
        wait(&mut harness);
        let text = format!("{free} free of 994 GB");
        assert!(harness.query_by_label(&text).is_some(), "{text}");
    }
    // Less has been free since the scan that was saved.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(3);
    wait(&mut harness);
    assert!(harness.query_by_label("311 GB free of 994 GB").is_some());
    Ok(())
}

#[test]
fn free_space_is_only_lit_where_it_is_drawn() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    let is_lit = |harness: &Harness<'_, App>| {
        let button = harness.get_by_label("Free Space");
        button.accesskit_node().toggled() == Some(Toggled::True)
    };
    assert!(is_lit(&harness));
    harness.state_mut().open(Path::new("/Users"));
    wait(&mut harness);
    assert!(!is_lit(&harness));
    harness.state_mut().ask(Command::Top);
    harness.run_steps(3);
    assert!(is_lit(&harness));
    Ok(())
}

#[test]
fn a_scan_says_how_many_items_there_are_to_get_through() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    let is_counting = |harness: &Harness<'_, App>, doing: &str| {
        let label = harness.query_by_label_contains(doing);
        label.is_some_and(|label| {
            let said = label.accesskit_node().value().unwrap_or_default();
            said.contains(" of about ") && said.contains(" items, ")
        })
    };
    // macOS knows how many are on a drive, but not in a folder.
    harness.state_mut().open(Path::new("/Volumes/Photos"));
    harness.run_steps(3);
    assert!(is_counting(&harness, "Scanning: "));
    assert!(has_colour(&harness, banner::WORKING));
    assert!(has_colour(&harness, banner::DONE));
    wait(&mut harness);
    assert!(!has_colour(&harness, banner::WORKING));
    harness.state_mut().open(Path::new("/Users/alex/Developer"));
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("Scanning: ").is_some());
    assert!(!is_counting(&harness, "Scanning: "));
    wait(&mut harness);
    // The last scan does.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(3);
    assert!(is_counting(&harness, "Refreshing: "));
    Ok(())
}

#[test]
fn a_refresh_can_be_stopped_and_leaves_the_old_map() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    let old = "Showing a saved scan from 31 October, 09:05. Click to refresh.";
    assert!(harness.query_by_label("Stop").is_none());
    assert!(!harness.state().offers(Command::Stop));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(3);
    assert!(harness.query_by_label(old).is_none());
    harness.get_by_label("Stop").click();
    harness.run_steps(3);
    assert!(!harness.state().is_scanning());
    assert!(harness.query_by_label(old).is_some());
    let stopped = "Stopped. This is still the scan from 31 October, 09:05";
    assert!(harness.query_by_label(stopped).is_some());
    Ok(())
}

#[test]
fn stopping_a_first_scan_goes_back_to_the_start() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    let photos = Path::new("/Volumes/Photos");
    harness.state_mut().open(photos);
    harness.run_steps(3);
    assert!(harness.state().is_scanning());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Period);
    harness.run_steps(3);
    assert!(!harness.state().is_busy());
    assert_eq!(harness.state().folder(), None);
    // Half a scan is not kept.
    let scans = Cache::new(folder.path().join("scans"));
    assert!(scans.saved_at(photos).is_none());
    Ok(())
}

#[test]
fn a_refresh_shows_what_has_changed_since_the_saved_scan() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    assert!(harness.query_by_label("Changes").is_none());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(3);
    wait(&mut harness);
    harness.get_by_label("Changes").click();
    harness.run_steps(3);
    let total = "+24.5 GB since 31 October, 09:05";
    assert!(harness.query_by_label(total).is_some());
    // Something new, something gone and something larger.
    for (name, grown) in [
        ("Metropolis (1927).mkv", "+31.2 GB"),
        ("Old Linux.vm", "-24.0 GB"),
        ("containers.raw", "+4.7 GB"),
    ] {
        let row = harness.query_by_label_contains(name);
        let row = row.ok_or_else(|| format!("no {name}"))?;
        let row = row.accesskit_node();
        let said = row.value().or(row.label()).unwrap_or_default();
        assert!(said.contains(grown), "{said}");
    }
    Ok(())
}

#[test]
fn the_button_to_scan_again_says_how_long_it_took_and_waits_its_turn() -> TestResult {
    let folder = tempdir()?;
    let mut harness = window(&folder)?;
    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    let place = harness.get_by_label("Scan Again").rect().center();
    harness.event(Event::PointerMoved(place));
    harness.run_steps(60);
    let hint = "Scan all of Macintosh HD again";
    assert!(harness.query_by_label_contains(hint).is_some());
    assert!(
        harness
            .query_by_label_contains("The last scan took 2.1 s")
            .is_some()
    );

    harness.get_by_label("Scan Again").click();
    harness.run_steps(3);
    let button = harness.get_by_label("Scan Again");
    assert!(button.accesskit_node().is_disabled());
    wait(&mut harness);
    assert!(
        !harness
            .get_by_label("Scan Again")
            .accesskit_node()
            .is_disabled()
    );
    Ok(())
}
