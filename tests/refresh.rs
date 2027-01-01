//! Opening a saved scan, and refreshing it.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::date::format as date;
use tempfile::{TempDir, tempdir};

type TestResult = Result<(), Box<dyn Error>>;

struct Disk {
    _folder: TempDir,
    root: PathBuf,
    scans: PathBuf,
}

/// `films/old/reel`, and somewhere to save scans.
fn disk() -> Result<Disk, Box<dyn Error>> {
    let folder = tempdir()?;
    let base = folder.path().canonicalize()?;
    let root = base.join("disk");
    fs::create_dir_all(root.join("films/old"))?;
    fs::write(root.join("films/old/reel"), vec![1; 100_000])?;
    Ok(Disk {
        _folder: folder,
        root,
        scans: base.join("scans"),
    })
}

fn open(disk: &Disk) -> Harness<'static, App> {
    open_with(disk, App::open)
}

fn open_with(disk: &Disk, open: fn(&mut App, &Path)) -> Harness<'static, App> {
    let mut app = App::new(Mac {
        scans: Cache::new(disk.scans.clone()),
        ..Mac::inert("/Users/sam")
    });
    open(&mut app, &disk.root);
    let mut harness = Harness::builder()
        .with_size(vec2(900.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    wait(&mut harness);
    harness
}

fn wait(harness: &mut Harness<'_, App>) {
    harness.step();
    while harness.state().is_busy() {
        thread::yield_now();
        harness.step();
    }
    harness.run_steps(3);
}

fn has_banner(harness: &Harness<'_, App>) -> bool {
    harness.query_by_label_contains(" scan from ").is_some()
}

fn has_row(harness: &Harness<'_, App>, name: &str) -> bool {
    harness
        .query_by_label_contains(&format!("{name}, "))
        .is_some()
}

fn press(harness: &mut Harness<'_, App>, keys: &[Key]) {
    for &key in keys {
        harness.key_press(key);
        harness.run_steps(2);
    }
}

#[test]
fn a_folder_seen_before_opens_as_it_was_until_refreshed() -> TestResult {
    let disk = disk()?;
    let harness = open(&disk);
    assert!(!has_banner(&harness));
    assert!(harness.query_by_label_contains("scanned ").is_some());
    assert!(has_row(&harness, "films"));
    drop(harness);

    fs::create_dir(disk.root.join("music"))?;
    fs::write(disk.root.join("music/song"), vec![1; 50_000])?;
    let mut harness = open(&disk);
    assert!(has_banner(&harness));
    assert!(!has_row(&harness, "music"));

    harness.get_by_label_contains("Click to refresh").click();
    // The banner stays until the new map is there, so that nothing jumps.
    while !has_row(&harness, "music") {
        assert!(has_banner(&harness));
        harness.step();
    }
    wait(&mut harness);
    assert!(!has_banner(&harness));
    assert!(has_row(&harness, "music"));
    drop(harness);

    // The refreshed scan is the one saved.
    assert!(has_row(&open(&disk), "music"));
    Ok(())
}

#[test]
fn the_start_screen_says_when_a_favourite_was_scanned() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk);
    harness.get_by_label("Favourite").click();
    harness.run_steps(2);
    harness.get_by_label("Open").click();
    // Long enough for it to look again.
    harness.run_steps(120);
    assert!(harness.query_by_label_contains("scanned ").is_some());
    Ok(())
}

#[test]
fn refreshing_keeps_your_place_and_the_way_back() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk);
    let into_old = [Key::ArrowDown, Key::Enter, Key::ArrowDown, Key::Enter];
    press(&mut harness, &into_old);
    assert_eq!(harness.state().folder(), Some(disk.root.join("films/old")));

    fs::write(disk.root.join("films/old/new reel"), vec![1; 50_000])?;
    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(2);
    wait(&mut harness);
    assert_eq!(harness.state().folder(), Some(disk.root.join("films/old")));
    assert!(has_row(&harness, "new reel"));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::OpenBracket);
    harness.run_steps(2);
    assert_eq!(harness.state().folder(), Some(disk.root.join("films")));
    Ok(())
}

#[test]
fn if_the_folder_on_show_is_gone_the_nearest_one_left_is_shown() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk);
    let into_old = [Key::ArrowDown, Key::Enter, Key::ArrowDown, Key::Enter];
    press(&mut harness, &into_old);
    fs::remove_dir_all(disk.root.join("films/old"))?;
    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(2);
    wait(&mut harness);
    assert_eq!(harness.state().folder(), Some(disk.root.join("films")));
    Ok(())
}

#[test]
fn a_failed_refresh_keeps_the_old_map() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk);
    fs::remove_dir_all(&disk.root)?;
    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(2);
    wait(&mut harness);
    assert!(has_row(&harness, "films"));
    assert!(harness.query_by_label_contains("can't read").is_some());
    Ok(())
}

#[test]
fn a_damaged_saved_scan_is_scanned_again() -> TestResult {
    let disk = disk()?;
    drop(open(&disk));
    for file in fs::read_dir(&disk.scans)? {
        fs::write(file?.path(), "nonsense")?;
    }
    let harness = open(&disk);
    assert!(!has_banner(&harness));
    assert!(has_row(&harness, "films"));
    assert_eq!(
        harness.state().folder().as_deref(),
        Some(Path::new(&disk.root))
    );
    Ok(())
}

#[test]
fn opening_afresh_scans_again_even_with_a_saved_scan() -> TestResult {
    let disk = disk()?;
    drop(open(&disk));
    fs::create_dir(disk.root.join("music"))?;
    fs::write(disk.root.join("music/song"), vec![1; 500_000])?;
    assert!(!has_row(&open(&disk), "music"));
    assert!(has_row(&open_with(&disk, App::open_afresh), "music"));
    // What it found is saved in place of the old scan.
    assert!(has_row(&open(&disk), "music"));
    Ok(())
}

#[test]
fn a_date_has_its_year_only_if_that_is_not_this_year() {
    let day = |number: u64| UNIX_EPOCH + Duration::from_secs(number * 86_400 + 43_200);
    // 1 and 2 January 1971, and 2 June 1970, at midday UTC.
    let (new_year, next_day, june) = (day(365), day(366), day(152));
    assert!(date(new_year, next_day).starts_with("1 January, "));
    assert!(date(june, next_day).starts_with("2 June 1970, "));
}

fn refresh(harness: &mut Harness<'_, App>) {
    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(2);
    wait(harness);
}

#[test]
fn a_refresh_lists_what_has_changed_and_it_is_still_there_next_time() -> TestResult {
    let disk = disk()?;
    fs::write(disk.root.join("films/lost"), vec![1; 300_000])?;
    let mut harness = open(&disk);
    // There is nothing to compare the first scan with.
    assert!(harness.query_by_label("Changes").is_none());

    fs::remove_file(disk.root.join("films/lost"))?;
    fs::write(disk.root.join("films/old/reel 2"), vec![1; 600_000])?;
    refresh(&mut harness);
    harness.get_by_label("Changes").click();
    harness.run_steps(3);
    let check = |harness: &Harness<'_, App>| {
        assert!(harness.query_by_label_contains(" since ").is_some());
        assert!(harness.query_by_label_contains("reel 2, +").is_some());
        assert!(
            harness
                .query_by_label_contains(", New  ·  films/old")
                .is_some()
        );
        assert!(harness.query_by_label_contains("lost, -").is_some());
        assert!(
            harness
                .query_by_label_contains(", Gone  ·  films")
                .is_some()
        );
    };
    check(&harness);
    // The keys pass over what has gone, and open the folder of what is new.
    press(&mut harness, &[Key::ArrowDown, Key::ArrowDown, Key::Enter]);
    assert_eq!(harness.state().folder(), Some(disk.root.join("films/old")));
    assert!(harness.query_by_label_contains("reel 2, +").is_some());
    assert!(harness.query_by_label_contains("lost, -").is_none());
    drop(harness);

    let mut harness = open(&disk);
    assert!(has_banner(&harness));
    harness.get_by_label("Changes").click();
    harness.run_steps(3);
    check(&harness);

    refresh(&mut harness);
    let nothing = "Nothing here has changed since ";
    assert!(harness.query_by_label_contains(nothing).is_some());
    Ok(())
}

#[test]
fn a_button_beside_the_date_scans_everything_again() -> TestResult {
    let disk = disk()?;
    let mut harness = open(&disk);
    press(&mut harness, &[Key::ArrowDown, Key::Enter]);
    fs::create_dir(disk.root.join("music"))?;
    fs::write(disk.root.join("music/song"), vec![1; 50_000])?;

    harness.get_by_label("Scan Again").click();
    harness.step();
    harness.step();
    assert!(harness.state().is_busy());
    wait(&mut harness);
    // From the top, though a folder in it was on show.
    press(&mut harness, &[Key::Escape]);
    assert!(has_row(&harness, "music"));
    Ok(())
}
