//! Comparing a scan with a folder or another scan, with no window.

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::SystemTime;

use midden::cache::Cache;
use midden::tree::{SharedTree, Tree};
use midden::{scan, scan_mode};
use tempfile::{TempDir, tempdir};

type TestResult = Result<(), Box<dyn Error>>;

/// A drive that has failed since it was scanned, and a backup of most of it.
struct Setup {
    folder: TempDir,
}

impl Setup {
    fn new() -> Result<Self, Box<dyn Error>> {
        let setup = Self { folder: tempdir()? };
        let drive = setup.path("drive");
        fs::create_dir_all(drive.join("Dropped/Caf\u{e9}"))?;
        fs::create_dir_all(drive.join("Dropped/lost/inner"))?;
        fs::write(drive.join("Dropped/Caf\u{e9}/menu"), "soup")?;
        fs::write(drive.join("Dropped/Caf\u{e9}/bill"), "12345")?;
        fs::write(drive.join("Dropped/lost/inner/film\nname"), vec![1; 5_000])?;
        fs::write(drive.join("Dropped/lost/note"), "1")?;
        fs::write(drive.join("elsewhere"), "1")?;
        scan_mode::run(&drive, &setup.path("drive.scan"), scan::scan)?;
        fs::remove_dir_all(&drive)?;

        let mirror = setup.path("backup/Dropped-Mirror");
        fs::create_dir_all(mirror.join("CAFE\u{301}"))?;
        fs::write(mirror.join("CAFE\u{301}/Menu"), "soup")?;
        fs::write(mirror.join("CAFE\u{301}/bill"), "1234")?;
        fs::create_dir(mirror.join("added"))?;
        fs::write(mirror.join("added/song"), "la la")?;
        Ok(setup)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn compare(&self, args: &[&str]) -> Result<Output, std::io::Error> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_midden"));
        command.env("HOME", self.path("home")).arg("compare");
        command.current_dir(self.folder.path()).args(args).output()
    }
}

fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

const MIRROR: [&str; 4] = ["drive.scan", "backup/Dropped-Mirror", "--from", "dropped"];

#[test]
fn says_what_is_missing_once_the_drive_is_gone() -> TestResult {
    let setup = Setup::new()?;
    let found = setup.compare(&MIRROR)?;
    let text = said(&found);
    assert_eq!(found.status.code(), Some(1), "{found:?}");
    assert!(
        text.contains("Only in the first: 2 files, 5.0 KB"),
        "{text}"
    );
    assert!(text.contains("Different size: 1 file, 5 bytes"), "{text}");
    assert!(text.contains("The same: 1 file\n"), "{text}");
    assert!(text.contains("lost  (the whole folder)"), "{text}");
    assert!(
        text.contains("Only in the second: 1 file, 5 bytes"),
        "{text}"
    );
    assert!(text.contains("added  (the whole folder)"), "{text}");
    assert!(!text.contains("note"), "{text}");
    assert!(!text.contains("elsewhere"), "{text}");

    let every = said(&setup.compare(&[&MIRROR[..], &["--files"]].concat())?);
    // On one line, whatever is in the name.
    assert!(
        every.contains("inner/film\\nname  (5,000 bytes)"),
        "{every}"
    );
    assert!(every.contains("song  (5 bytes)"), "{every}");
    assert!(every.contains("bill  (5 bytes, now 4 bytes)"), "{every}");
    Ok(())
}

#[test]
fn a_scan_does_as_well_as_the_folder_itself() -> TestResult {
    let setup = Setup::new()?;
    scan_mode::run(
        &setup.path("backup"),
        &setup.path("backup.scan"),
        scan::scan,
    )?;
    let args = ["drive.scan", "backup.scan", "--from", "Dropped"];
    let args = [&args[..], &["--in", "Dropped-Mirror"]].concat();
    let text = said(&setup.compare(&args)?);
    assert!(
        text.contains("Only in the first: 2 files, 5.0 KB"),
        "{text}"
    );
    Ok(())
}

#[test]
fn nothing_is_missing_from_the_same_scan() -> TestResult {
    let setup = Setup::new()?;
    let found = setup.compare(&["drive.scan", "drive.scan"])?;
    assert_eq!(found.status.code(), Some(0), "{found:?}");
    assert!(said(&found).contains("Nothing is missing from the second"));
    Ok(())
}

#[test]
fn a_scan_saved_by_the_window_can_be_compared() -> TestResult {
    let setup = Setup::new()?;
    let saved = |unreadable, folder: &str| -> Result<PathBuf, Box<dyn Error>> {
        let mut tree = Tree::new("/Volumes/Gone");
        let cafe = tree.add_folder(tree.top(), "Caf\u{e9}");
        tree.add_file(cafe, "menu", 4_096);
        tree.add_file(cafe, "lost", 8_192);
        let cache = Cache::new(setup.path(folder));
        cache.save(&SharedTree::new(tree), unreadable, None, SystemTime::now())?;
        let file = fs::read_dir(setup.path(folder))?
            .next()
            .ok_or("not saved")??;
        Ok(file.path())
    };
    let compare = |file: &Path| {
        let file = file.to_string_lossy();
        setup.compare(&[&file, "backup/Dropped-Mirror"])
    };
    let text = said(&compare(&saved(0, "scans")?)?);
    assert!(text.contains("Only in the first: 1 file, 8.1 KB"), "{text}");
    assert!(text.contains("only the space each file took up"), "{text}");
    let text = said(&compare(&saved(3, "others")?)?);
    assert!(text.contains("couldn't read 3 items"), "{text}");

    // With nothing found missing, it still can't promise that.
    let scan = saved(3, "more")?;
    let same = setup.compare(&[&scan.to_string_lossy(), &scan.to_string_lossy()])?;
    assert_eq!(same.status.code(), Some(1));
    assert!(
        !said(&same).contains("Nothing is missing from the second"),
        "{same:?}"
    );
    assert!(said(&same).contains("Nothing was found to be missing from the second, but"));
    Ok(())
}

#[test]
fn a_saved_list_is_private_and_never_written_over_anything() -> TestResult {
    let setup = Setup::new()?;
    let args = [&MIRROR[..], &["--to", "list.txt"]].concat();
    let found = setup.compare(&args)?;
    assert_eq!(found.status.code(), Some(1), "{found:?}");
    assert!(!said(&found).contains("whole folder"));
    let list = setup.path("list.txt");
    assert!(fs::read_to_string(&list)?.contains("lost  (the whole folder)"));
    assert_eq!(fs::metadata(&list)?.permissions().mode() & 0o777, 0o600);

    fs::write(&list, "a letter")?;
    assert_eq!(setup.compare(&args)?.status.code(), Some(2));
    assert_eq!(fs::read_to_string(&list)?, "a letter");
    Ok(())
}

#[test]
fn trouble_is_not_taken_for_a_difference() -> TestResult {
    let setup = Setup::new()?;
    fs::write(setup.path("letter"), "a letter to somebody")?;
    fs::create_dir(setup.path("empty"))?;
    for (args, says) in [
        (&["backup", "backup"][..], "has to be a scan"),
        (&["letter", "backup"], "isn't a scan"),
        (&["drive.scan", "/Volumes/not a drive"], "can't read"),
        (&["drive.scan", "empty"], "no files"),
        (&["drive.scan", "backup", "--from", "other"], "no folder"),
        (&["drive.scan", "backup", "--from", "/Dropped"], "no folder"),
    ] {
        let found = setup.compare(args)?;
        assert_eq!(found.status.code(), Some(2), "{args:?}");
        let error = String::from_utf8(found.stderr)?;
        assert!(error.contains(says), "{args:?}: {error}");
    }
    Ok(())
}

#[test]
fn something_added_to_a_backup_is_listed_but_is_no_failure() -> TestResult {
    let setup = Setup::new()?;
    let backup = setup.path("backup");
    scan_mode::run(&backup, &setup.path("backup.scan"), scan::scan)?;
    fs::write(backup.join("new"), "12")?;
    let found = setup.compare(&["backup.scan", "backup"])?;
    assert_eq!(found.status.code(), Some(0), "{found:?}");
    assert!(said(&found).contains("Only in the second: 1 file, 2 bytes"));
    Ok(())
}
