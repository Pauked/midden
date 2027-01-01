//! Scanning one folder again, in the map of everything around it.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use midden::app::{App, Mac};
use midden::cache::Cache;
use midden::demo;
use midden::disk::Disk as _;
use midden::keys::Command;
use midden::records::Records;
use midden::system::MacDisk;
use midden::tree::Tree;
use tempfile::{TempDir, tempdir};

type TestResult = Result<(), Box<dyn Error>>;
type Window = Harness<'static, App>;

const AGAIN: &str = "Scan This Folder Again";

struct Disk {
    _folder: TempDir,
    root: PathBuf,
    base: PathBuf,
}

impl Disk {
    /// `films/reel` and `music/song`.
    fn new() -> Result<Self, Box<dyn Error>> {
        let folder = tempdir()?;
        let base = folder.path().canonicalize()?;
        let disk = Self {
            _folder: folder,
            root: base.join("disk"),
            base,
        };
        disk.write("films/reel", 200_000)?;
        disk.write("music/song", 100_000)?;
        Ok(disk)
    }

    fn write(&self, file: &str, length: usize) -> TestResult {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, vec![1; length])?;
        Ok(())
    }

    fn records(&self) -> Records {
        Records::new(self.base.join("kept/scans.toml"))
    }

    fn open(&self) -> Window {
        let mut app = App::new(Mac {
            scans: Cache::new(self.base.join("kept/scans")),
            records: self.records(),
            ..Mac::inert("/Users/sam")
        });
        app.open(&self.root);
        let mut window = window(app);
        wait(&mut window);
        window
    }

    fn saved(&self) -> Result<Tree, Box<dyn Error>> {
        let saved = Cache::new(self.base.join("kept/scans")).load(&self.root);
        Ok(saved.ok_or("nothing saved")?.tree)
    }

    fn has(&self, tree: &Tree, file: &str) -> bool {
        tree.node_at(&self.root.join(file)).is_some()
    }
}

fn window(app: App) -> Window {
    Harness::builder()
        .with_size(vec2(1100.0, 700.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app)
}

fn wait(window: &mut Window) {
    window.step();
    while window.state().is_busy() {
        thread::yield_now();
        window.step();
    }
    window.run_steps(3);
}

fn ask_for(window: &mut Window, row: &str) {
    window.get_by_label_contains(row).click_secondary();
    window.run_steps(3);
    window.get_by_label(AGAIN).click();
    window.run_steps(2);
}

fn scan_again(window: &mut Window, row: &str) {
    ask_for(window, row);
    wait(window);
}

fn says(window: &Window, text: &str) -> bool {
    window.query_by_label_contains(text).is_some()
}

#[test]
fn only_that_folder_is_looked_in_and_the_rest_stays() -> TestResult {
    let disk = Disk::new()?;
    let mut window = disk.open();
    let scanned = Cache::new(disk.base.join("kept/scans")).saved_at(&disk.root);
    disk.write("films/new reel", 300_000)?;
    fs::remove_file(disk.root.join("films/reel"))?;
    disk.write("music/new song", 100_000)?;
    scan_again(&mut window, "films, ");
    assert!(says(&window, "Scanned films again"));

    let tree = disk.saved()?;
    assert!(disk.has(&tree, "films/new reel"));
    assert!(!disk.has(&tree, "films/reel"));
    assert!(disk.has(&tree, "music/song"));
    assert!(!disk.has(&tree, "music/new song"));
    assert_eq!(tree.files(), 2);
    let size = |name: &str| {
        tree.folder_at(&disk.root.join(name))
            .map(|id| tree.size(id))
    };
    let both = size("films")
        .zip(size("music"))
        .ok_or("a folder has gone")?;
    assert_eq!(tree.size(tree.root()), both.0 + both.1);

    // It is still the same whole scan, and no other is in the history.
    let after = Cache::new(disk.base.join("kept/scans")).saved_at(&disk.root);
    assert_eq!(scanned, after);
    assert_eq!(disk.records().load()?.len(), 1);
    Ok(())
}

#[test]
fn its_newer_date_is_kept_until_everything_is_scanned_again() -> TestResult {
    let disk = Disk::new()?;
    let mut window = disk.open();
    let newer = |window: &Window, name: &str| {
        let start = format!("{name} ");
        let mut labels = window.query_all_by_label_contains(&start);
        labels.any(|label| {
            let text = label.accesskit_node().value().unwrap_or_default();
            text.starts_with(name) && text.contains(':')
        })
    };
    assert!(!newer(&window, "films"));
    scan_again(&mut window, "films, ");
    assert!(newer(&window, "films"));
    drop(window);

    // Opened again from what was saved.
    let mut window = disk.open();
    assert!(says(&window, "Click to refresh"));
    assert!(newer(&window, "films"));
    scan_again(&mut window, "music, ");
    assert!(says(&window, "2 folders since"));

    window.state_mut().ask(Command::Refresh);
    wait(&mut window);
    assert!(!says(&window, "folders since"));
    drop(window);
    assert!(!says(&disk.open(), "folders since"));
    Ok(())
}

#[test]
fn changes_are_of_that_folder_and_say_so() -> TestResult {
    let disk = Disk::new()?;
    let mut window = disk.open();
    disk.write("films/new reel", 1_000_000)?;
    scan_again(&mut window, "films, ");
    window.get_by_label("Changes").click();
    window.run_steps(3);
    assert!(says(&window, "new reel"));
    assert!(says(&window, ", in films only"));

    window.state_mut().open(&disk.root.join("music"));
    window.run_steps(3);
    assert!(says(&window, "Only films has been scanned since"));
    Ok(())
}

/// How many bytes files with a name in both folders come to, on the map.
fn counted(disk: &Disk) -> Result<(u64, u64), Box<dyn Error>> {
    let tree = disk.saved()?;
    Ok((tree.files(), tree.size(tree.root())))
}

#[test]
fn a_file_with_a_name_outside_the_folder_is_still_counted_once() -> TestResult {
    let disk = Disk::new()?;
    disk.write("films/shared", 500_000)?;
    fs::hard_link(
        disk.root.join("films/shared"),
        disk.root.join("music/shared too"),
    )?;
    let mut window = disk.open();
    let before = counted(&disk)?;
    // One of them has it, whichever was looked in first.
    for row in ["films, ", "music, ", "films, "] {
        scan_again(&mut window, row);
        assert_eq!(counted(&disk)?, before, "after scanning {row}");
    }
    Ok(())
}

#[test]
fn new_files_with_several_names_are_counted_once_whichever_folder_is_first() -> TestResult {
    let disk = Disk::new()?;
    let mut window = disk.open();
    let before = counted(&disk)?;
    disk.write("films/shared", 500_000)?;
    for name in ["films/shared too", "music/shared"] {
        fs::hard_link(disk.root.join("films/shared"), disk.root.join(name))?;
    }
    scan_again(&mut window, "films, ");
    let after = counted(&disk)?;
    assert_eq!(after.0, before.0 + 1);
    assert!(after.1 >= before.1 + 500_000 && after.1 < before.1 + 600_000);
    scan_again(&mut window, "music, ");
    assert_eq!(counted(&disk)?, after);
    Ok(())
}

#[test]
fn a_folder_that_has_gone_is_taken_off_the_map() -> TestResult {
    let disk = Disk::new()?;
    let mut window = disk.open();
    fs::remove_dir_all(disk.root.join("films"))?;
    scan_again(&mut window, "films, ");
    assert!(says(&window, "films has gone, so it's off the map"));
    assert!(!says(&window, "films, "));
    let tree = disk.saved()?;
    assert!(!disk.has(&tree, "films"));
    let music = tree.folder_at(&disk.root.join("music")).ok_or("gone too")?;
    assert_eq!(tree.size(tree.root()), tree.size(music));
    assert_eq!(tree.files(), 1);
    window.get_by_label("Changes").click();
    window.run_steps(3);
    assert!(says(&window, "Gone"));
    Ok(())
}

#[test]
fn all_of_what_has_gone_is_taken_off_from_a_folder_in_it() -> TestResult {
    let disk = Disk::new()?;
    disk.write("films/old/reel", 50_000)?;
    let mut window = disk.open();
    window.state_mut().open(&disk.root.join("films"));
    window.run_steps(3);
    fs::remove_dir_all(disk.root.join("films"))?;
    scan_again(&mut window, "old, ");
    assert!(says(&window, "films has gone"));
    assert_eq!(window.state().folder().as_deref(), Some(&*disk.root));
    assert!(!disk.has(&disk.saved()?, "films"));
    Ok(())
}

#[test]
fn nothing_is_taken_off_the_map_if_the_drive_is_not_there() -> TestResult {
    let disk = Disk::new()?;
    let mut window = disk.open();
    let before = counted(&disk)?;
    fs::rename(&disk.root, disk.base.join("unplugged"))?;
    scan_again(&mut window, "films, ");
    assert!(says(&window, "may be a drive that isn't connected"));
    assert!(says(&window, "films, "));
    assert_eq!(counted(&disk)?, before);
    Ok(())
}

#[test]
fn nothing_is_taken_off_the_map_if_it_cannot_be_told() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let disk = Disk::new()?;
    disk.write("films/old/reel", 50_000)?;
    let mut window = disk.open();
    let before = counted(&disk)?;
    window.state_mut().open(&disk.root.join("films"));
    window.run_steps(3);
    let films = disk.root.join("films");
    fs::set_permissions(&films, fs::Permissions::from_mode(0o000))?;
    scan_again(&mut window, "old, ");
    fs::set_permissions(&films, fs::Permissions::from_mode(0o755))?;
    assert!(!says(&window, "has gone"));
    assert_eq!(counted(&disk)?, before);
    Ok(())
}

#[test]
fn a_file_that_is_missing_says_so_and_offers_to_put_the_map_right() -> TestResult {
    let disk = Disk::new()?;
    disk.write("films/old/reel two", 50_000)?;
    drop(disk.open());
    let mut window = disk.open();
    assert!(says(&window, "Click to refresh"));
    window.state_mut().open(&disk.root.join("films/old"));
    window.run_steps(3);
    fs::remove_dir_all(disk.root.join("films/old"))?;
    disk.write("films/new reel", 10_000)?;
    window.key_press(Key::ArrowDown);
    window.run_steps(3);
    window.state_mut().ask(Command::OpenFile);
    window.run_steps(3);
    let problem = window.get_by_label_contains("reel two isn't there any more. It was in old");
    // Across the top, in place of the yellow strip.
    assert!(problem.rect().bottom() < 120.0);
    assert!(!says(&window, "Click to refresh"));

    window.get_by_label("Dismiss").click();
    window.run_steps(3);
    assert!(!says(&window, "isn't there any more"));
    assert!(says(&window, "Click to refresh"));

    window.state_mut().ask(Command::OpenFile);
    window.run_steps(3);
    // `old` has gone as well, so it is the one above that.
    window.get_by_label("Scan films Again").click();
    wait(&mut window);
    assert!(!says(&window, "isn't there any more"));
    let tree = disk.saved()?;
    assert!(!disk.has(&tree, "films/old"));
    assert!(disk.has(&tree, "films/new reel"));
    Ok(())
}

#[test]
fn a_new_folder_is_found_by_scanning_the_one_it_is_in() -> TestResult {
    let disk = Disk::new()?;
    disk.write("films/old/reel", 50_000)?;
    let mut window = disk.open();
    let before = counted(&disk)?;
    disk.write("films/family/clip", 400_000)?;
    scan_again(&mut window, "films, ");
    let tree = disk.saved()?;
    assert!(disk.has(&tree, "films/family/clip"));
    assert_eq!(tree.files(), before.0 + 1);
    assert!(tree.size(tree.root()) >= before.1 + 400_000);
    Ok(())
}

#[test]
fn the_map_stays_if_the_folder_cannot_be_read() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let disk = Disk::new()?;
    let mut window = disk.open();
    let films = disk.root.join("films");
    fs::set_permissions(&films, fs::Permissions::from_mode(0o000))?;
    scan_again(&mut window, "films, ");
    fs::set_permissions(&films, fs::Permissions::from_mode(0o755))?;
    assert!(says(&window, "can't read all of"));
    assert!(disk.has(&disk.saved()?, "films/reel"));
    Ok(())
}

#[test]
fn the_top_has_the_usual_scan_in_its_menu_and_files_have_none() -> TestResult {
    let disk = Disk::new()?;
    let mut window = disk.open();
    window.get_by_label("disk").click_secondary();
    window.run_steps(3);
    assert!(window.query_by_label(AGAIN).is_none());
    assert_eq!(window.query_all_by_label("Scan Again").count(), 2);
    window.key_press(Key::Escape);
    window.run_steps(3);

    window.state_mut().open(&disk.root.join("films"));
    window.run_steps(3);
    window.get_by_label_contains("reel, ").click_secondary();
    window.run_steps(3);
    assert!(window.query_by_label("Copy Path").is_some());
    assert!(window.query_by_label(AGAIN).is_none());
    Ok(())
}

#[test]
fn it_can_be_stopped_and_only_one_scan_runs_at_once() -> TestResult {
    let folder = tempdir()?;
    let mut window = window(App::new(demo::mac(folder.path())?));
    window.state_mut().open(Path::new("/"));
    wait(&mut window);
    ask_for(&mut window, "Users, ");
    assert!(says(&window, "Refreshing Users: "));
    assert!(says(&window, "Still showing the scan from 31 October"));

    window
        .get_by_label_contains("Applications, ")
        .click_secondary();
    window.run_steps(3);
    assert!(window.get_by_label(AGAIN).accesskit_node().is_disabled());
    window.key_press(Key::Escape);
    window.run_steps(3);
    window.key_press_modifiers(Modifiers::COMMAND, Key::Period);
    window.run_steps(3);
    assert!(!window.state().is_busy());
    assert!(says(
        &window,
        "Stopped. This is still the scan from 31 October"
    ));
    assert!(says(&window, "562 GB"));
    Ok(())
}

#[test]
fn some_folders_can_only_be_scanned_with_the_rest() -> TestResult {
    let reason = |root: &str, folder: &str| {
        let reason = MacDisk.why_not_alone(Path::new(root), Path::new(folder));
        reason.unwrap_or_default()
    };
    assert!(reason("/", "/dev").contains("another drive"));
    let backup = "/Volumes/Old/Backups.backupdb/Mac/2015-01-01";
    assert!(reason("/Volumes/Old", backup).contains("several of these backups"));
    let folder = tempdir()?;
    fs::create_dir(folder.path().join("films"))?;
    let films = folder.path().join("films");
    assert_eq!(MacDisk.why_not_alone(folder.path(), &films), None);
    Ok(())
}

#[test]
fn dates_above_the_folder_are_put_right() {
    let mut whole = Tree::new("/disk");
    let films = whole.add_folder(whole.top(), "films");
    let other = whole.add_file(whole.top(), "other", 50);
    let reel = whole.add_file(films, "reel", 100);
    whole.set_modified(other, 5);
    whole.set_modified(reel, 9);
    whole.sort();
    let mut newer = Tree::new("/disk/films");
    let small = newer.add_file(newer.top(), "small", 10);
    newer.set_modified(small, 3);
    let Some(tree) = whole.with_folder(films, &newer) else {
        panic!("there is room");
    };
    assert_eq!(tree.size(tree.root()), 60);
    assert_eq!(tree.files(), 2);
    assert_eq!(tree.modified(tree.root()), Some(5));
    assert_eq!(tree.modified(films.node()), Some(3));
    assert_eq!(tree.children(tree.root()), [other, films.node()]);
    // The one it was made from is as it was.
    assert_eq!(whole.size(whole.root()), 150);
}

#[test]
fn a_file_counted_in_the_folder_stays_though_one_outside_looks_like_it() {
    let mut whole = Tree::new("/disk");
    let films = whole.add_folder(whole.top(), "films");
    let (reel, copy) = (
        whole.add_file(films, "reel", 100),
        whole.add_file(whole.top(), "copy", 100),
    );
    whole.set_modified(reel, 9);
    whole.set_modified(copy, 9);
    let scan = |name: &str| {
        let mut newer = Tree::new("/disk/films").with_links();
        // Its other name is somewhere outside the folder.
        newer.note_name(7, 2, newer.top(), name.as_ref());
        let file = newer.add_file(newer.top(), name, 100);
        newer.set_modified(file, 9);
        newer.note_counted(7, file);
        whole.with_folder(films, &newer).map(|tree| tree.files())
    };
    assert_eq!(scan("reel"), Some(2));
    // Not there before, so what it looks like is taken to be its other name.
    assert_eq!(scan("new name"), Some(1));
}

#[test]
fn a_full_map_has_no_room_for_more() {
    let mut whole = Tree::with_limit("/disk", 3);
    let films = whole.add_folder(whole.top(), "films");
    let mut newer = Tree::new("/disk/films");
    newer.add_file(newer.top(), "a", 1);
    newer.add_file(newer.top(), "b", 1);
    assert!(whole.with_folder(films, &newer).is_none());
}
