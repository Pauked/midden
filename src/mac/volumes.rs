//! The drives that can be scanned, and how full they are.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::disk::Drive;
use crate::scan::SECOND_VIEW;

const VOLUMES: &str = "/Volumes";
const KILOBYTE: u64 = 1024;

/// The main disk, then the others by name. Asks only for what macOS already
/// knows, so a sleeping drive is not woken.
#[must_use]
pub fn drives() -> Vec<Drive> {
    let mounts = output_of(&mut Command::new("/sbin/mount"));
    let mut drives: Vec<Drive> = mounted()
        .into_iter()
        .filter(|volume| is_listed(&volume.path, &mounts))
        .map(|volume| Drive {
            name: name(&volume.path),
            path: volume.path,
            total: volume.total,
            free: volume.free,
        })
        .collect();
    drives.sort_by_key(|drive| (drive.path != Path::new("/"), drive.name.to_lowercase()));
    drives
}

/// How many files and folders macOS says are on the drive at `root`, if one is
/// there. The main disk's are on two volumes, which a scan sees as one.
#[must_use]
pub fn items(root: &Path) -> Option<u64> {
    let volumes = mounted();
    let items_at = |path: &Path| {
        let volume = volumes.iter().find(|volume| volume.path == path)?;
        // Some kinds of drive don't say.
        Some(volume.items).filter(|&items| items > 0)
    };
    let items = items_at(root)?;
    let rest = match root == Path::new("/") {
        true => items_at(Path::new(SECOND_VIEW)).unwrap_or(0),
        false => 0,
    };
    Some(items + rest)
}

/// Whether the drive a path is on is there, judged without looking at the disk.
#[must_use]
pub fn is_connected(path: &Path, drives: &[Drive]) -> bool {
    path.strip_prefix(VOLUMES).map_or(true, |below| {
        below.iter().next().is_none_or(|name| {
            let volume = Path::new(VOLUMES).join(name);
            drives.iter().any(|drive| drive.path == volume)
        })
    })
}

/// A volume that is in use, as `df` describes it.
#[derive(Debug, PartialEq, Eq)]
struct Volume {
    path: PathBuf,
    total: u64,
    free: u64,
    items: u64,
}

/// Whether the drive a folder is on says it is an SSD. One that doesn't say is
/// taken for a spinning drive, as those say nothing.
#[must_use]
pub fn is_solid_state(folder: &Path) -> bool {
    let Some(on) = volume_of(folder) else {
        return false;
    };
    let info = output_of(Command::new("/usr/sbin/diskutil").arg("info").arg(on.path));
    says_solid_state(&info)
}

/// Whether one folder can be in several places on the drive `folder` is on, as
/// Time Machine has them in its backups on HFS+. A folder doesn't say so itself.
#[must_use]
pub fn can_link_folders(folder: &Path) -> bool {
    let mounts = output_of(&mut Command::new("/sbin/mount"));
    volume_of(folder).is_some_and(|on| is_hfs(&on.path, &mounts))
}

fn is_hfs(path: &Path, mounts: &str) -> bool {
    options(path, mounts).is_some_and(|options| options.split(", ").next() == Some("hfs"))
}

fn volume_of(folder: &Path) -> Option<Volume> {
    let table = output_of(Command::new("/bin/df").arg("-nki").arg(folder));
    table.lines().find_map(volume)
}

fn says_solid_state(info: &str) -> bool {
    info.lines()
        .filter_map(|line| line.split_once(':'))
        .any(|(what, answer)| what.trim() == "Solid State" && answer.trim() == "Yes")
}

/// `-n` is for what macOS already knows, `-k` for sizes in kilobytes, and `-i`
/// for the number of items.
fn mounted() -> Vec<Volume> {
    let table = output_of(Command::new("/bin/df").arg("-nki"));
    table.lines().filter_map(volume).collect()
}

/// Empty if it can't be run, so there are no drives to list.
fn output_of(command: &mut Command) -> String {
    match command.output() {
        Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
        Err(error) => {
            tracing::warn!(%error, "can't ask macOS about the drives");
            String::new()
        }
    }
}

/// Reads a line of `df`: what is mounted, its size, used, free and percentage
/// full, its items, room for more and their percentage, and where it is. The
/// first and last can have spaces in them. The heading has no numbers, so it is
/// passed over.
fn volume(line: &str) -> Option<Volume> {
    let (sizes, rest) = line.split_once("% ")?;
    // From the right: percentage full, free, used and size.
    let mut sizes = sizes.split_whitespace().rev().skip(1);
    let free: u64 = sizes.next()?.parse().ok()?;
    let _used: u64 = sizes.next()?.parse().ok()?;
    let total: u64 = sizes.next()?.parse().ok()?;
    let (items, rest) = next_word(rest)?;
    let (_room, rest) = next_word(rest)?;
    let (_percentage, path) = next_word(rest)?;
    Some(Volume {
        path: PathBuf::from(path.trim_start()),
        total: total * KILOBYTE,
        free: free * KILOBYTE,
        items: items.parse().ok()?,
    })
}

fn next_word(text: &str) -> Option<(&str, &str)> {
    text.trim_start().split_once(' ')
}

/// Leaves out the system's own volumes, and discs and disk images, which have
/// nothing to clear. The main disk is always listed, though macOS keeps its
/// system half read-only.
fn is_listed(path: &Path, mounts: &str) -> bool {
    if path == Path::new("/") {
        return true;
    }
    options(path, mounts).is_some_and(|options| {
        !options
            .split(", ")
            .any(|option| option == "nobrowse" || option == "read-only")
    })
}

/// The kind of volume mounted at `path`, then how it is mounted. `mounts` is what
/// `mount` says, with a line for each:
/// `/dev/disk4s1 on /Volumes/Photos (apfs, local, journaled)`.
fn options<'a>(path: &Path, mounts: &'a str) -> Option<&'a str> {
    let place = format!(" on {}", path.display());
    mounts.lines().find_map(|line| {
        let (mount, options) = line.strip_suffix(')')?.rsplit_once(" (")?;
        mount.ends_with(&place).then_some(options)
    })
}

/// What to call a drive or folder: the last part of its path, or the main
/// disk's own name.
#[must_use]
pub fn name(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    name.or_else(main_disk_name)
        .unwrap_or_else(|| "Main disk".to_owned())
}

/// The main disk's name is a link to `/` among the other volumes.
fn main_disk_name() -> Option<String> {
    let entries = fs::read_dir(VOLUMES).ok()?;
    entries.flatten().find_map(|entry| {
        let target = fs::read_link(entry.path()).ok()?;
        (target == Path::new("/")).then(|| entry.file_name().to_string_lossy().into_owned())
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Volume, drives, is_connected, is_listed, items, says_solid_state, volume};
    use crate::disk::Drive;

    #[test]
    fn lists_the_main_disk_first_with_its_size() {
        let drives = drives();
        let main = drives.first();
        assert_eq!(main.map(|drive| drive.path.as_path()), Some(Path::new("/")));
        assert!(main.is_some_and(|drive| drive.total > drive.free && drive.free > 0));
    }

    #[test]
    fn only_a_whole_drive_has_a_number_of_items() {
        assert!(items(Path::new("/")).is_some_and(|items| items > 100_000));
        assert_eq!(items(Path::new("/Users")), None);
    }

    #[test]
    fn a_drive_is_an_ssd_only_if_it_says_so() {
        let info = |answer| format!("   Protocol:      USB\n   Solid State:   {answer}\n");
        assert!(says_solid_state(&info("Yes")));
        assert!(!says_solid_state(&info("No")));
        assert!(!says_solid_state(&info("Info not available")));
        assert!(!says_solid_state(""));
    }

    #[test]
    fn leaves_out_system_volumes_and_discs() {
        let mounts = "\
/dev/disk3s1s1 on / (apfs, sealed, local, read-only, journaled)
/dev/disk3s6 on /System/Volumes/VM (apfs, local, noexec, nobrowse)
/dev/disk5s1 on /Volumes/Disc (hfs, local, read-only, mounted by sam)
/dev/disk6s1 on /Volumes/Photos (old) (apfs, local, journaled)
//sam@example.com/films on /Volumes/films (smbfs, nodev, nosuid, mounted by sam)";
        let is_listed = |path| is_listed(Path::new(path), mounts);
        assert!(is_listed("/"));
        assert!(is_listed("/Volumes/Photos (old)"));
        assert!(is_listed("/Volumes/films"));
        assert!(!is_listed("/Volumes/Disc"));
        assert!(!is_listed("/System/Volumes/VM"));
        // Unplugged since `df` was asked.
        assert!(!is_listed("/Volumes/Photos"));
    }

    #[test]
    fn reads_what_df_says_whatever_the_drive_is_called() {
        let photos = |path: &str| {
            Some(Volume {
                path: path.into(),
                total: 4096,
                free: 1024,
                items: 7,
            })
        };
        let line = "/dev/disk7s1  4  3  1  75%  7  90  8%   /Volumes/Photos";
        assert_eq!(volume(line), photos("/Volumes/Photos"));
        let line = "map of photos 4  3  1  75%  7  90  8%   /Volumes/50% of photos";
        assert_eq!(volume(line), photos("/Volumes/50% of photos"));
        // There is no percentage for a volume with no room for items.
        let line = "map auto_home 0  0  0  100%  0  0  -   /System/Volumes/Data/home";
        assert!(volume(line).is_some_and(|volume| volume.items == 0));
        let heading =
            "Filesystem 1024-blocks Used Available Capacity iused ifree %iused  Mounted on";
        assert_eq!(volume(heading), None);
    }

    #[test]
    fn knows_when_a_drive_is_unplugged() {
        let photos = Drive {
            name: "Photos".to_owned(),
            path: "/Volumes/Photos".into(),
            total: 2,
            free: 1,
        };
        let drives = [photos];
        assert!(is_connected(Path::new("/Users/sam"), &drives));
        assert!(is_connected(Path::new("/Volumes/Photos/2020"), &drives));
        assert!(!is_connected(Path::new("/Volumes/Music/albums"), &drives));
    }
}
