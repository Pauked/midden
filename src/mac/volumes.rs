//! The drives that can be scanned, and how full they are.

use std::ffi::{CStr, OsStr};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

use crate::disk::Drive;
use crate::scan::SECOND_VIEW;

const VOLUMES: &str = "/Volumes";

/// The main disk, then the others by name. Asks only for what macOS already
/// knows, so a sleeping drive is not woken.
#[must_use]
pub fn drives() -> Vec<Drive> {
    let mut drives: Vec<Drive> = mounted().iter().filter_map(drive).collect();
    drives.sort_by_key(|drive| (drive.path != Path::new("/"), drive.name.to_lowercase()));
    drives
}

/// How many files and folders macOS says are on the drive at `root`, if one is
/// there. The main disk's are on two volumes, which a scan sees as one.
#[must_use]
pub fn items(root: &Path) -> Option<u64> {
    let volumes = mounted();
    let items_at = |path: &Path| {
        let volume = volumes
            .iter()
            .find(|volume| mounted_at(volume).as_deref() == Some(path))?;
        // Some kinds of drive don't say.
        Some(volume.f_files.saturating_sub(volume.f_ffree)).filter(|&items| items > 0)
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

fn mounted() -> Vec<libc::statfs> {
    // SAFETY: with no buffer it only returns how many there are.
    let count = unsafe { libc::getfsstat(ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    // A few spare, in case one is mounted in between.
    let room = usize::try_from(count).unwrap_or(0) + 4;
    let mut mounted: Vec<libc::statfs> = Vec::with_capacity(room);
    let Ok(bytes) = i32::try_from(room * size_of::<libc::statfs>()) else {
        return Vec::new();
    };
    // SAFETY: the buffer has room for `bytes`, and the call fills in as many
    // whole entries as it returns.
    unsafe {
        let filled = libc::getfsstat(mounted.as_mut_ptr(), bytes, libc::MNT_NOWAIT);
        mounted.set_len(usize::try_from(filled).unwrap_or(0).min(room));
    }
    mounted
}

fn mounted_at(volume: &libc::statfs) -> Option<PathBuf> {
    // The bytes are the same whether or not they are signed.
    let path: Vec<u8> = volume.f_mntonname.iter().map(|&c| c as u8).collect();
    let path = CStr::from_bytes_until_nul(&path).ok()?;
    Some(PathBuf::from(OsStr::from_bytes(path.to_bytes())))
}

fn drive(volume: &libc::statfs) -> Option<Drive> {
    let path = mounted_at(volume)?;
    if !is_listed(&path, volume.f_flags) {
        return None;
    }
    let block = u64::from(volume.f_bsize);
    Some(Drive {
        name: name(&path),
        path,
        total: volume.f_blocks * block,
        free: volume.f_bavail * block,
    })
}

/// Leaves out the system's own volumes, and discs and disk images, which have
/// nothing to clear. The main disk is always listed, though macOS keeps its
/// system half read-only.
fn is_listed(path: &Path, flags: u32) -> bool {
    let is_set = |flag: i32| flags & flag.cast_unsigned() != 0;
    path == Path::new("/") || !(is_set(libc::MNT_DONTBROWSE) || is_set(libc::MNT_RDONLY))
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

    use super::{drives, is_connected, is_listed, items};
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
    fn leaves_out_system_volumes_and_discs() {
        let (hidden, read_only) = (
            libc::MNT_DONTBROWSE.cast_unsigned(),
            libc::MNT_RDONLY.cast_unsigned(),
        );
        assert!(is_listed(Path::new("/"), read_only));
        assert!(is_listed(Path::new("/Volumes/Photos"), 0));
        assert!(!is_listed(Path::new("/Volumes/Disc"), read_only));
        assert!(!is_listed(Path::new("/System/Volumes/VM"), hidden));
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
