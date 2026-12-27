use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use midden::cache::Cache;
use midden::disk::Space;
use midden::tree::{NodeId, SharedTree, Tree};
use tempfile::tempdir;

type TestResult = Result<(), Box<dyn Error>>;

const SPACE: Space = Space {
    total: 9_000_000,
    free: 2_000_000,
};

fn disk(root: &str) -> Tree {
    let mut tree = Tree::new(root);
    let top = tree.top();
    let films = tree.add_folder(top, "films");
    tree.add_folder(films, "empty");
    let film = tree.add_file(films, "日本語 \"quoted\"\nname", 3_000_000);
    tree.set_modified(film, 1_793_437_500);
    tree.add_file(top, "note", 5);
    tree.sort();
    tree
}

type Item = (PathBuf, u64, bool, Option<u64>);

/// Everything in a tree, in the order it is shown.
fn contents(tree: &Tree) -> Vec<Item> {
    fn add(tree: &Tree, id: NodeId, found: &mut Vec<Item>) {
        found.push((
            tree.path(id),
            tree.size(id),
            tree.is_folder(id),
            tree.modified(id),
        ));
        for &child in tree.children(id) {
            add(tree, child, found);
        }
    }
    let mut found = Vec::new();
    add(tree, tree.root(), &mut found);
    found
}

fn only_file(folder: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let mut files = fs::read_dir(folder)?;
    let file = files.next().ok_or("nothing saved")??;
    assert!(files.next().is_none());
    Ok(file.path())
}

#[test]
fn a_scan_comes_back_as_it_was_saved() -> TestResult {
    let folder = tempdir()?;
    let cache = Cache::new(folder.path().join("scans"));
    let tree = SharedTree::new(disk("/disk"));
    assert!(cache.load(Path::new("/disk")).is_none());
    assert!(cache.saved_at(Path::new("/disk")).is_none());

    cache.save(&tree, 7, Some(SPACE), SystemTime::now())?;
    let saved = cache.load(Path::new("/disk")).ok_or("not saved")?;
    assert_eq!(contents(&saved.tree), contents(&tree.lock()));
    assert_eq!(saved.tree.files(), 2);
    assert_eq!(saved.unreadable, 7);
    assert_eq!(saved.space, Some(SPACE));
    assert_eq!(cache.saved_at(Path::new("/disk")), Some(saved.time));
    assert!(saved.time.elapsed()? < Duration::from_secs(60));
    assert!(cache.load(Path::new("/other")).is_none());
    Ok(())
}

#[test]
fn only_the_user_can_read_it() -> TestResult {
    let folder = tempdir()?;
    let scans = folder.path().join("scans");
    Cache::new(scans.clone()).save(&SharedTree::new(disk("/disk")), 0, None, SystemTime::now())?;
    let mode = |path: &Path| fs::metadata(path).map(|found| found.permissions().mode() & 0o777);
    assert_eq!(mode(&scans)?, 0o700);
    assert_eq!(mode(&only_file(&scans)?)?, 0o600);
    Ok(())
}

#[test]
fn a_damaged_file_is_ignored() -> TestResult {
    let folder = tempdir()?;
    let cache = Cache::new(folder.path().to_owned());
    cache.save(&SharedTree::new(disk("/disk")), 0, None, SystemTime::now())?;
    let file = only_file(folder.path())?;
    let good = fs::read(&file)?;
    for length in 0..good.len() {
        fs::write(&file, &good[..length])?;
        assert!(cache.load(Path::new("/disk")).is_none(), "cut to {length}");
    }
    for index in 0..good.len() {
        let mut bad = good.clone();
        bad[index] ^= 0x40;
        fs::write(&file, bad)?;
        assert!(cache.load(Path::new("/disk")).is_none(), "byte {index}");
    }
    Ok(())
}

#[test]
fn keeps_the_latest_scan_of_the_last_ten_folders() -> TestResult {
    let folder = tempdir()?;
    let cache = Cache::new(folder.path().to_owned());
    let start = SystemTime::now() - Duration::from_secs(1000);
    for number in 0..12_u8 {
        let root = format!("/disk {number}");
        for _ in 0..2 {
            cache.save(&SharedTree::new(disk(&root)), 0, None, SystemTime::now())?;
        }
        // Dates a second apart, so there is no doubt which is oldest.
        for file in fs::read_dir(folder.path())? {
            let file = fs::File::options().write(true).open(file?.path())?;
            if file.metadata()?.modified()? > start + Duration::from_secs(500) {
                file.set_modified(start + Duration::from_secs(number.into()))?;
            }
        }
    }
    let kept: Vec<u8> = (0..12)
        .filter(|number| {
            cache
                .saved_at(Path::new(&format!("/disk {number}")))
                .is_some()
        })
        .collect();
    assert_eq!(kept, (2..12).collect::<Vec<u8>>());
    Ok(())
}
