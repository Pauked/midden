//! Scanning to a file, with no window.

mod disk_image;

use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use midden::scan;
use midden::scan_file::{self, Record};
use midden::scan_mode;
use midden::tree::{NodeId, Tree};
use tempfile::{TempDir, tempdir};

use disk_image::HfsDisk;

type TestResult = Result<(), Box<dyn Error>>;

/// A folder to scan, and another to put scans in.
struct Setup {
    disk: TempDir,
    scans: TempDir,
}

impl Setup {
    fn new() -> Result<Self, Box<dyn Error>> {
        let (disk, scans) = (tempdir()?, tempdir()?);
        fs::create_dir(disk.path().join("films"))?;
        fs::write(disk.path().join("films/日本語\nfilm"), vec![1; 10_001])?;
        fs::write(disk.path().join("note"), "12345")?;
        Ok(Self { disk, scans })
    }

    fn file(&self) -> PathBuf {
        self.scans.path().join("disk.scan")
    }

    /// The names of what is beside the scan, which should be nothing.
    fn others(&self) -> Result<Vec<PathBuf>, Box<dyn Error>> {
        let entries = fs::read_dir(self.scans.path())?.collect::<Result<Vec<_>, _>>()?;
        let paths = entries.into_iter().map(|entry| entry.path());
        Ok(paths.filter(|path| *path != self.file()).collect())
    }
}

fn run(root: &Path, to: &Path) -> Result<scan_mode::Report, scan_mode::Problem> {
    scan_mode::run(root, to, scan::scan)
}

fn find(tree: &Tree, path: &Path) -> Result<NodeId, String> {
    let node = tree.node_at(path);
    node.ok_or_else(|| format!("{} is missing", path.display()))
}

#[test]
fn a_scan_comes_back_with_names_lengths_and_dates() -> TestResult {
    let setup = Setup::new()?;
    let report = run(setup.disk.path(), &setup.file())?;
    assert_eq!((report.files, report.folders), (2, 1));
    assert!(report.unreadable.is_empty());

    let Record { tree, time, .. } = scan_file::read(&setup.file())?;
    let root = fs::canonicalize(setup.disk.path())?;
    assert_eq!(tree.name(tree.root()), root.as_os_str());
    let film = find(&tree, &root.join("films/日本語\nfilm"))?;
    assert_eq!(tree.length(film), Some(10_001));
    assert!(tree.size(film) >= 10_001);
    assert!(tree.modified(film).is_some());
    assert_eq!(tree.length(find(&tree, &root.join("note"))?), Some(5));
    assert!(time.elapsed()?.as_secs() < 60);
    assert!(setup.others()?.is_empty());
    Ok(())
}

#[test]
fn every_name_of_a_hard_linked_file_is_kept_but_its_size_counts_once() -> TestResult {
    let setup = Setup::new()?;
    let folder = setup.disk.path();
    let before = run(folder, &setup.file())?.bytes;
    fs::hard_link(folder.join("note"), folder.join("films/same note"))?;
    let report = run(folder, &setup.file())?;
    assert_eq!((report.files, report.bytes), (3, before));

    let tree = scan_file::read(&setup.file())?.tree;
    let root = fs::canonicalize(folder)?;
    let both = [root.join("note"), root.join("films/same note")];
    let both = both.map(|path| find(&tree, &path));
    let mut again = 0;
    for node in both {
        let node = node?;
        assert_eq!(tree.length(node), Some(5));
        again += usize::from(tree.is_counted_elsewhere(node));
    }
    assert_eq!(again, 1);
    Ok(())
}

#[test]
fn only_the_user_can_read_it() -> TestResult {
    let setup = Setup::new()?;
    run(setup.disk.path(), &setup.file())?;
    let mode = || fs::metadata(setup.file()).map(|file| file.permissions().mode() & 0o777);
    assert_eq!(mode()?, 0o600);
    // Even in place of one that anybody could read, or half of one.
    fs::set_permissions(setup.file(), fs::Permissions::from_mode(0o644))?;
    let half = setup.scans.path().join("disk.scan.new");
    fs::write(&half, "midden sc")?;
    fs::set_permissions(&half, fs::Permissions::from_mode(0o644))?;
    run(setup.disk.path(), &setup.file())?;
    assert_eq!(mode()?, 0o600);
    assert!(setup.others()?.is_empty());
    Ok(())
}

#[test]
fn what_could_not_be_read_is_reported_and_saved() -> TestResult {
    let setup = Setup::new()?;
    let locked = setup.disk.path().join("locked");
    fs::create_dir(&locked)?;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000))?;
    let report = run(setup.disk.path(), &setup.file());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700))?;

    let locked = fs::canonicalize(locked)?;
    let report = report?;
    assert_eq!(report.unreadable, std::slice::from_ref(&locked));
    assert!(report.to_string().contains("1 item couldn't be read"));
    assert_eq!(scan_file::read(&setup.file())?.unreadable, [locked]);
    Ok(())
}

/// Tries `scan` over a good one, which must fail and leave it as it was.
fn assert_good_one_is_kept(
    setup: &Setup,
    says: &str,
    scan: impl FnOnce() -> Result<scan_mode::Report, scan_mode::Problem>,
) -> TestResult {
    let good = fs::read(setup.file())?;
    match scan() {
        Ok(_) => return Err(format!("it should have said {says}").into()),
        Err(problem) => assert!(problem.to_string().contains(says), "{problem}"),
    }
    assert!(good == fs::read(setup.file())?);
    assert!(setup.others()?.is_empty(), "{:?}", setup.others()?);
    Ok(())
}

#[test]
fn a_failed_scan_leaves_the_last_one_alone() -> TestResult {
    let setup = Setup::new()?;
    let (disk, file) = (setup.disk.path(), setup.file());
    run(disk, &file)?;

    assert_good_one_is_kept(&setup, "stopped", || {
        scan_mode::run(disk, &file, |root, tree| {
            tree.stop();
            scan::scan(root, tree)
        })
    })?;
    assert_good_one_is_kept(&setup, "too many", || {
        scan_mode::run(disk, &file, |root, tree| {
            *tree.lock() = Tree::with_limit(root, 3).with_details();
            scan::scan(root, tree)
        })
    })?;
    // Shut to midden, as a drive is that macOS won't let it look at.
    fs::set_permissions(disk, fs::Permissions::from_mode(0o000))?;
    let shut = assert_good_one_is_kept(&setup, "can't read", || run(disk, &file));
    fs::set_permissions(disk, fs::Permissions::from_mode(0o700))?;
    shut?;
    fs::remove_file(disk.join("note"))?;
    fs::remove_dir_all(disk.join("films"))?;
    assert_good_one_is_kept(&setup, "no files", || run(disk, &file))?;
    let gone = disk.join("gone");
    assert_good_one_is_kept(&setup, "can't open", || run(&gone, &file))
}

#[test]
fn a_drive_unplugged_during_a_scan_leaves_the_last_one_alone() -> TestResult {
    let setup = Setup::new()?;
    let drive = HfsDisk::new()?;
    fs::write(drive.path().join("film"), vec![1; 10_000])?;
    run(&drive.path(), &setup.file())?;

    let mut unplugged = Ok(());
    assert_good_one_is_kept(&setup, "went away", || {
        scan_mode::run(&drive.path(), &setup.file(), |root, tree| {
            // The scan itself saw nothing wrong.
            let found = scan::scan(root, tree);
            unplugged = drive.unplug();
            found
        })
    })?;
    unplugged
}

#[test]
fn only_a_scan_of_the_same_folder_is_replaced() -> TestResult {
    let (setup, other) = (Setup::new()?, Setup::new()?);
    let (disk, file) = (setup.disk.path(), setup.file());
    run(other.disk.path(), &file)?;
    assert_good_one_is_kept(&setup, "is a scan of", || run(disk, &file))?;
    for text in [
        "",
        "a letter",
        "midden scan 3\n",
        "midden scan 4\nnot really",
    ] {
        fs::write(&file, text)?;
        assert_good_one_is_kept(&setup, "isn't a scan", || run(disk, &file))?;
    }
    fs::remove_file(&file)?;
    // Somebody's own file, that happens to have the name of an unfinished scan.
    let own = setup.scans.path().join("disk.scan.new");
    fs::write(&own, "a letter")?;
    assert!(run(disk, &file).is_err());
    assert_eq!(fs::read_to_string(own)?, "a letter");
    Ok(())
}

#[test]
fn it_does_not_make_the_folder_for_the_file() -> TestResult {
    let setup = Setup::new()?;
    let folder = setup.scans.path().join("unplugged");
    assert!(run(setup.disk.path(), &folder.join("disk.scan")).is_err());
    assert!(!folder.exists());
    Ok(())
}

#[test]
fn two_scans_to_one_file_at_once_do_not_mix() -> TestResult {
    let setup = Setup::new()?;
    let (disk, file) = (setup.disk.path(), setup.file());
    let mut second = None;
    scan_mode::run(disk, &file, |root, tree| {
        second = Some(run(disk, &file));
        scan::scan(root, tree)
    })?;
    let second = second.ok_or("never tried")?;
    assert!(second.is_err_and(|problem| problem.to_string().contains("another scan")));
    assert_eq!(scan_file::read(&file)?.tree.files(), 2);
    Ok(())
}

#[test]
fn a_damaged_file_is_refused() -> TestResult {
    let setup = Setup::new()?;
    run(setup.disk.path(), &setup.file())?;
    let good = fs::read(setup.file())?;
    for length in 0..good.len() {
        fs::write(setup.file(), &good[..length])?;
        assert!(scan_file::read(&setup.file()).is_err(), "cut to {length}");
    }
    fs::write(setup.file(), [good.as_slice(), b"more"].concat())?;
    assert!(scan_file::read(&setup.file()).is_err());
    fs::write(setup.file(), &good)?;
    let contents = |record: Record| -> Vec<_> {
        let tree = record.tree;
        let nodes = tree
            .nodes()
            .map(|id| (tree.path(id), tree.size(id), tree.length(id)));
        nodes.collect()
    };
    let expected = contents(scan_file::read(&setup.file())?);
    for index in 0..good.len() {
        let mut bad = good.clone();
        bad[index] ^= 0x40;
        fs::write(setup.file(), bad)?;
        // A few bits of a gzip file are spare, such as its own date. If one of
        // those is wrong, nothing that was saved is.
        if let Ok(record) = scan_file::read(&setup.file()) {
            assert_eq!(contents(record), expected, "byte {index}");
        }
    }
    Ok(())
}

/// The program itself, with a home folder of its own for its log.
fn midden(home: &Path, args: &[&OsStr]) -> Result<Output, std::io::Error> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_midden"));
    command.env("HOME", home).args(args).output()
}

#[test]
fn the_command_says_what_it_did_and_fails_with_an_error() -> TestResult {
    let (setup, home) = (Setup::new()?, tempdir()?);
    let (disk, file) = (setup.disk.path().as_os_str(), setup.file());
    let args = |folder| ["scan".as_ref(), folder, "--to".as_ref(), file.as_os_str()];
    let done = midden(home.path(), &args(disk))?;
    assert!(done.status.success(), "{done:?}");
    let said = String::from_utf8(done.stdout)?;
    assert!(said.contains("2 files and 1 folder"), "{said}");
    assert!(said.contains("Everything could be read"), "{said}");
    // The window's own scans and history are nothing to do with it.
    let library = home.path().join("Library");
    assert!(!library.join("Caches").exists());
    assert!(!library.join("Application Support").exists());

    let good = fs::read(&file)?;
    let failed = midden(home.path(), &args("/Volumes/not a drive".as_ref()))?;
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8(failed.stderr)?.contains("is its drive connected?"));
    assert!(good == fs::read(&file)?);
    Ok(())
}
