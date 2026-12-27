//! The invented Mac for screenshots, which must never show anything real.

use std::collections::HashSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use midden::app::App;
use midden::config::{Config, Environment};
use midden::demo::{self, DemoDisk};
use midden::disk::Disk;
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
    let banner = "Showing a saved scan from 31 October, 09:05. Click to refresh.";
    harness.get_by_label(banner).click();
    harness.step();
    wait(&mut harness);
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
fn drives_are_as_full_as_the_scan_says() -> TestResult {
    for drive in demo::drives() {
        let tree = scan(drive.path.to_str().ok_or("not text")?)?;
        assert_eq!(tree.size(tree.root()), drive.total - drive.free);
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
