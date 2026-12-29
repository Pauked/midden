use std::collections::HashSet;
use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use midden::mac::listing::{self, Kind, PART};
use midden::scan::{self, ScanError};
use midden::tree::{NodeId, SharedTree, Tree};
use tempfile::{TempDir, tempdir};

type TestResult = Result<(), Box<dyn Error>>;

struct Scan {
    tree: Tree,
    unreadable: Vec<PathBuf>,
}

fn scan(root: &Path) -> Result<Scan, ScanError> {
    let shared = SharedTree::new(Tree::new(root));
    let unreadable = scan::scan(root, &shared)?;
    let tree = std::mem::replace(&mut *shared.lock(), Tree::new(""));
    Ok(Scan { tree, unreadable })
}

fn child(scan: &Scan, parent: NodeId, name: &str) -> Option<NodeId> {
    let tree = &scan.tree;
    let mut children = tree.children(parent).iter().copied();
    children.find(|&node| tree.name(node) == OsStr::new(name))
}

fn space_used(path: &Path) -> Result<u64, std::io::Error> {
    Ok(fs::metadata(path)?.blocks() * 512)
}

#[test]
fn finds_files_at_every_level_with_the_space_they_use() -> TestResult {
    let disk = tempdir()?;
    fs::create_dir_all(disk.path().join("outer/inner"))?;
    fs::write(disk.path().join("top"), vec![1; 10_000])?;
    fs::write(disk.path().join("outer/inner/deep"), vec![1; 50_000])?;
    let scan = scan(disk.path())?;

    let root = scan.tree.root();
    let top = space_used(&disk.path().join("top"))?;
    let deep = space_used(&disk.path().join("outer/inner/deep"))?;
    assert!(top >= 10_000 && deep >= 50_000);
    assert_eq!(
        child(&scan, root, "top").map(|n| scan.tree.size(n)),
        Some(top)
    );
    assert_eq!(
        child(&scan, root, "outer").map(|n| scan.tree.size(n)),
        Some(deep)
    );
    assert_eq!(scan.tree.size(root), top + deep);
    assert_eq!(scan.tree.files(), 2);
    let children = scan.tree.children(root);
    assert!(children.is_sorted_by_key(|&n| std::cmp::Reverse(scan.tree.size(n))));
    Ok(())
}

#[test]
fn counts_a_hard_linked_file_once() -> TestResult {
    let disk = tempdir()?;
    fs::write(disk.path().join("one"), vec![1; 10_000])?;
    fs::hard_link(disk.path().join("one"), disk.path().join("two"))?;
    let scan = scan(disk.path())?;

    assert_eq!(
        scan.tree.size(scan.tree.root()),
        space_used(&disk.path().join("one"))?
    );
    Ok(())
}

/// An empty disk in the older Mac format, HFS+, which is put away when dropped.
struct HfsDisk {
    folder: TempDir,
}

impl HfsDisk {
    fn new() -> Result<Self, Box<dyn Error>> {
        let disk = Self { folder: tempdir()? };
        let image = disk.folder.path().join("disk.dmg");
        let create = ["create", "-size", "20m", "-fs", "HFS+J", "-volname", "test"];
        hdiutil(Command::new("hdiutil").args(create).arg(&image))?;
        let attach = ["attach", "-nobrowse", "-mountpoint"];
        let mut attach_to = Command::new("hdiutil");
        hdiutil(attach_to.args(attach).arg(disk.path()).arg(&image))?;
        Ok(disk)
    }

    fn path(&self) -> PathBuf {
        self.folder.path().join("mounted")
    }
}

impl Drop for HfsDisk {
    fn drop(&mut self) {
        let mut detach = Command::new("hdiutil");
        if let Err(error) = hdiutil(detach.args(["detach", "-force"]).arg(self.path())) {
            eprintln!("can't put the test disk away: {error}");
        }
    }
}

fn hdiutil(command: &mut Command) -> TestResult {
    let output = command.output()?;
    match output.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&output.stderr).into()),
    }
}

/// As in a Time Machine backup on HFS+, where a folder that has not changed is
/// the same folder in every backup.
#[test]
fn counts_a_hard_linked_folder_once() -> TestResult {
    let disk = HfsDisk::new()?;
    let (first, second) = (disk.path().join("first"), disk.path().join("second"));
    fs::create_dir_all(first.join("same/inner"))?;
    fs::create_dir(&second)?;
    fs::write(first.join("same/inner/file"), vec![1; 50_000])?;
    fs::hard_link(first.join("same"), second.join("same"))?;
    fs::write(second.join("new"), vec![1; 10_000])?;
    let used = space_used(&first.join("same/inner/file"))? + space_used(&second.join("new"))?;

    let whole = scan(&disk.path())?;
    let inside = |name| {
        let folder = child(&whole, whole.tree.root(), name)?;
        child(&whole, folder, "same")
    };
    let times_found = ["first", "second"].into_iter().filter_map(inside).count();
    assert_eq!(times_found, 1);
    let ours: u64 = ["first", "second"]
        .into_iter()
        .filter_map(|name| child(&whole, whole.tree.root(), name))
        .map(|folder| whole.tree.size(folder))
        .sum();
    assert_eq!(ours, used);

    // On its own, a backup has everything in it.
    let one = scan(&second)?;
    assert_eq!(one.tree.files(), 2);
    assert_eq!(one.tree.size(one.tree.root()), used);
    Ok(())
}

#[test]
fn does_not_follow_symbolic_links() -> TestResult {
    let disk = tempdir()?;
    let elsewhere = tempdir()?;
    fs::write(elsewhere.path().join("big"), vec![1; 50_000])?;
    symlink(elsewhere.path(), disk.path().join("folder link"))?;
    symlink(disk.path(), disk.path().join("loop"))?;
    let scan = scan(disk.path())?;

    assert_eq!(scan.tree.size(scan.tree.root()), 0);
    Ok(())
}

#[test]
fn reports_folders_it_cannot_read_and_carries_on() -> TestResult {
    let disk = tempdir()?;
    let locked = disk.path().join("locked");
    fs::create_dir(&locked)?;
    fs::write(disk.path().join("readable"), vec![1; 10_000])?;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000))?;
    let result = scan(disk.path());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700))?;
    let scan = result?;

    assert_eq!(scan.unreadable, [locked]);
    assert!(scan.tree.size(scan.tree.root()) >= 10_000);
    Ok(())
}

#[test]
fn a_missing_root_is_an_error() -> TestResult {
    let disk = tempdir()?;
    assert!(scan(&disk.path().join("missing")).is_err());
    Ok(())
}

#[test]
fn finds_every_file_in_a_very_full_folder() -> TestResult {
    let disk = tempdir()?;
    // Long names, so the listing takes several reads.
    for number in 0..3000 {
        fs::write(disk.path().join(format!("{number:0>200}")), [1])?;
    }
    let scan = scan(disk.path())?;

    let tree = &scan.tree;
    let names: HashSet<_> = tree
        .children(tree.root())
        .iter()
        .map(|&n| tree.name(n))
        .collect();
    assert_eq!(names.len(), 3000);
    assert!(names.contains(OsStr::new(&format!("{:0>200}", 2999))));
    Ok(())
}

#[test]
fn a_very_full_folder_is_handed_over_in_parts_with_nothing_missed() -> TestResult {
    let disk = tempdir()?;
    // Links to one file, which are much quicker to make.
    let file = disk.path().join("0");
    fs::write(&file, "x")?;
    let count = PART * 2 + 5;
    for number in 1..count {
        symlink(&file, disk.path().join(number.to_string()))?;
    }
    let mut parts = Vec::new();
    let volume = listing::volume(disk.path())?;
    let end = listing::list(disk.path(), volume, |part| parts.push(part))?;
    assert!(!end.is_partial);
    assert!(!parts.is_empty());
    let names: HashSet<_> = parts.iter().flatten().chain(&end.entries).collect();
    assert_eq!(names.len(), count);

    let scan = scan(disk.path())?;
    assert_eq!(scan.tree.files(), count as u64);
    assert!(scan.unreadable.is_empty());
    Ok(())
}

#[test]
fn a_folder_where_another_volume_is_mounted_is_told_apart() -> TestResult {
    let root = Path::new("/");
    let mut entries = Vec::new();
    let end = listing::list(root, listing::volume(root)?, |part| entries.extend(part))?;
    entries.extend(end.entries);

    let kind = |name| entries.iter().find(|e| e.name == name).map(|e| &e.kind);
    assert_eq!(kind("dev"), Some(&Kind::OtherVolume));
    assert!(matches!(kind("usr"), Some(Kind::Folder { .. })));
    Ok(())
}

#[test]
fn stops_early_when_nobody_is_watching() -> TestResult {
    let disk = tempdir()?;
    fs::write(disk.path().join("file"), vec![1; 10_000])?;
    let shared = SharedTree::new(Tree::new(disk.path()));
    shared.stop();
    scan::scan(disk.path(), &shared)?;
    assert_eq!(shared.lock().files(), 0);
    Ok(())
}

#[test]
fn stops_adding_when_the_tree_is_full_and_keeps_what_it_has() -> TestResult {
    let disk = tempdir()?;
    for folder in ["one", "two", "three"] {
        fs::create_dir(disk.path().join(folder))?;
        for file in ["a", "b", "c"] {
            fs::write(disk.path().join(folder).join(file), vec![1; 1_000])?;
        }
    }
    let shared = SharedTree::new(Tree::with_limit(disk.path(), 6));
    let unreadable = scan::scan(disk.path(), &shared)?;
    let tree = shared.lock();
    assert!(!tree.has_room());
    assert_eq!(tree.places(), 6);
    // What it found still adds up.
    let files = tree.nodes().filter(|&node| !tree.is_folder(node)).count();
    assert_eq!(tree.files(), files as u64);
    // The folders it never got to are not in the sizes.
    assert!(!unreadable.is_empty());
    Ok(())
}
