//! The scan history: what is kept about each scan, and the window that lists it.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::{App, Mac};
use midden::demo;
use midden::keys::Command;
use midden::records::{Difference, Record, Records, since_last};
use tempfile::tempdir;

type TestResult = Result<(), Box<dyn Error>>;

fn record(root: &str, files: u64, bytes: u64) -> Record {
    Record {
        root: root.into(),
        time: 1_793_437_500,
        seconds: 2.0,
        files,
        bytes,
        unreadable: 1,
        version: "0.0.1".to_owned(),
        is_stopped: false,
        space: None,
    }
}

fn window(app: App) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(vec2(1100.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app);
    harness.run_steps(3);
    harness
}

fn wait(harness: &mut Harness<'_, App>) {
    while harness.state().is_busy() {
        thread::sleep(Duration::from_millis(5));
        harness.step();
    }
    harness.run_steps(3);
}

#[test]
fn changes_are_since_the_last_finished_scan_of_the_same_folder() {
    let stopped = Record {
        is_stopped: true,
        ..record("/disk", 2, 100)
    };
    let records = [
        record("/disk", 10, 5_000),
        record("/other", 99, 9_000),
        stopped,
        record("/disk", 12, 3_000),
    ];
    let change = Difference {
        files: 2,
        bytes: -2_000,
    };
    assert_eq!(since_last(&records, 3), Some(change));
    for first_or_stopped in 0..3 {
        assert_eq!(since_last(&records, first_or_stopped), None);
    }
}

#[test]
fn the_oldest_go_when_there_are_too_many() -> TestResult {
    let folder = tempdir()?;
    let records = Records::new(folder.path().join("history.toml"));
    records.replace((0..1_000).map(|files| record("/disk", files, 1)).collect())?;
    records.add(record("/disk", 1_000, 1))?;
    let kept = records.load()?;
    assert_eq!(kept.len(), 1_000);
    assert_eq!(kept.first().map(|record| record.files), Some(1));
    assert_eq!(kept.last(), Some(&record("/disk", 1_000, 1)));
    Ok(())
}

#[test]
fn a_file_that_makes_no_sense_is_left_as_it_is() -> TestResult {
    let folder = tempdir()?;
    let file = folder.path().join("history.toml");
    fs::write(&file, "not a history")?;
    let records = Records::new(file.clone());
    assert!(records.add(record("/disk", 1, 1)).is_err());
    assert_eq!(fs::read_to_string(&file)?, "not a history");
    let mut harness = window(App::new(Mac {
        records,
        ..Mac::inert("/Users/sam")
    }));
    harness.state_mut().ask(Command::ScanHistory);
    harness.run_steps(3);
    let problem = harness.query_by_label_contains("can't read the scan history");
    assert!(problem.is_some());
    Ok(())
}

#[test]
fn every_scan_is_kept_whether_it_is_the_first_a_refresh_or_stopped() -> TestResult {
    let base = tempdir()?;
    let records = Records::new(base.path().join("history.toml"));
    let mac = demo::mac(base.path())?;
    let mut harness = window(App::new(Mac {
        records: records.clone(),
        ..mac
    }));
    let photos = Path::new("/Volumes/Photos");
    harness.state_mut().open(photos);
    wait(&mut harness);
    let first = records.load()?;
    let [scan] = first.as_slice() else {
        return Err("there should be one".into());
    };
    assert_eq!(scan.root, photos);
    assert!(scan.files > 0 && scan.bytes > 0 && scan.seconds > 0.0);
    assert!(scan.space.is_some() && !scan.is_stopped);

    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(3);
    wait(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::R);
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Period);
    harness.run_steps(3);
    // The scan notices a little later that it has been stopped.
    let mut all = records.load()?;
    for _ in 0..200 {
        if all.len() == 3 {
            break;
        }
        thread::sleep(Duration::from_millis(10));
        all = records.load()?;
    }
    let stopped: Vec<bool> = all.iter().map(|record| record.is_stopped).collect();
    assert_eq!(stopped, [false, false, true]);
    assert_eq!(since_last(&all, 1).map(|change| change.bytes), Some(0));
    Ok(())
}

#[test]
fn the_window_lists_the_folder_on_show_and_can_be_cleared() -> TestResult {
    let base = tempdir()?;
    let mut harness = window(App::new(demo::mac(base.path())?));
    // From the start screen it is about everywhere.
    harness.get_by_label("Scan History").click();
    harness.run_steps(3);
    assert!(harness.query_all_by_label("Photos").count() > 1);
    assert!(harness.query_by_label("Stopped").is_some());
    harness.get_by_label("Close").click();
    harness.run_steps(3);

    harness.state_mut().open(Path::new("/"));
    wait(&mut harness);
    let keys = Modifiers::COMMAND | Modifiers::SHIFT;
    harness.key_press_modifiers(keys, Key::Y);
    harness.run_steps(3);
    assert!(harness.query_by_label("31 October, 09:05").is_some());
    assert!(harness.query_by_label("+18.7 GB").is_some());
    assert!(harness.query_by_label("Stopped").is_none());
    assert!(harness.query_by_label("Photos").is_none());

    // So does the date of the scan on show.
    harness.get_by_label("Close").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("+18.7 GB").is_none());
    harness.get_by_label("scanned 31 October, 09:05").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("+18.7 GB").is_some());

    harness.get_by_label("Clear History").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("31 October, 09:05").is_none());
    assert!(
        harness
            .query_by_label_contains("Every scan from now on")
            .is_some()
    );
    Ok(())
}

#[test]
fn what_is_said_about_the_last_row_does_not_cover_the_buttons() -> TestResult {
    let folder = tempdir()?;
    let records = Records::new(folder.path().join("history.toml"));
    records.add(record("/Volumes/Photos", 1_234, 1))?;
    let mut harness = window(App::new(Mac {
        records,
        ..Mac::inert("/Users/sam")
    }));
    harness.state_mut().ask(Command::ScanHistory);
    harness.run_steps(3);
    harness.get_by_label("1,234").hover();
    // It is only shown once the pointer has been still for a while.
    harness.run_steps(60);

    let tip = harness.get_by_label("/Volumes/Photos").rect();
    for button in ["Close", "Clear History"] {
        let button = harness.get_by_label(button).rect();
        assert!(!tip.intersects(button), "{tip:?} is over {button:?}");
    }
    Ok(())
}
