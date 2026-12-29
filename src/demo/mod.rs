//! An invented Mac for screenshots and showing people: `environment = "demo"`
//! in the `--config` file. Its disks exist only here, its date never changes,
//! and it never opens another program.

mod contents;
mod past;

use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use crate::app::Mac;
use crate::cache::Cache;
use crate::disk::{self, Disk, Drive, Space};
use crate::records::Records;
use crate::scan::ScanError;
use crate::settings::{Settings, SettingsError, Store};
use crate::tree::{NodeId, SharedTree, Tree};
use contents::{MAIN, PHOTOS};

pub const HOME: &str = "/Users/alex";
const PHOTOS_PATH: &str = "/Volumes/Photos";
/// Monday 2 November 2026, 14:32 UTC.
const NOW: u64 = 1_793_629_920;
/// Saturday 31 October 2026, 09:05 UTC.
const LAST_SCAN: u64 = 1_793_437_500;
/// In use on the main disk, but hidden from a scan, as on a real Mac.
pub const NOT_IN_SCAN: u64 = 24_000_000_000;
const MAIN_TOTAL: u64 = 994_662_584_320;
/// About how long a scan pretends to take, so the map can be seen filling in.
const SCAN_TIME: Duration = Duration::from_secs(2);

#[derive(Debug, thiserror::Error)]
pub enum DemoError {
    #[error("can't set up the demo: {0}")]
    Files(#[from] io::Error),
    #[error(transparent)]
    Settings(#[from] SettingsError),
}

/// The invented Mac, with a scan of its main disk saved two days ago, since
/// when a few things have changed. `folder` is for its settings and saved scans, and should start empty.
pub fn mac(folder: &Path) -> Result<Mac, DemoError> {
    let scans = Cache::new(folder.join("scans"));
    let disk = contents::main_disk_before();
    let used = disk.size(disk.root()) + NOT_IN_SCAN;
    let space = Some(Space {
        total: MAIN_TOTAL,
        free: MAIN_TOTAL.saturating_sub(used),
    });
    let disk = SharedTree::new(disk);
    scans.save(&disk, 0, space, time(LAST_SCAN))?;
    let records = Records::new(folder.join("scan-history.toml"));
    records.replace(past::records(&disk.read()))?;
    let store = Store::new(folder.join("settings.toml"));
    let home = PathBuf::from(HOME);
    store.save(&Settings {
        favourites: vec![home.join("Developer"), home.join("Movies"), home.clone()],
        ..Settings::default()
    })?;
    Ok(Mac {
        home,
        store,
        scans,
        records,
        disk: &DemoDisk,
        drives,
        choose_folder: || None,
        // Gone from the map until the next scan, like the rest of the pretence.
        trash: |_| Ok(()),
        log: None,
        open: |_, _| Err(io::Error::other("the demo never opens anything")),
        choose_app: || None,
        quick_look: |_| Err(io::Error::other("the demo has nothing to look at")),
        reveal: |_| Err(io::Error::other("the demo never opens the Finder")),
        visit: |_| Err(io::Error::other("the demo never opens anything")),
    })
}

/// Starts the demo's folder afresh, so that it always opens the same way.
pub fn empty(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => fs::create_dir_all(folder),
    }
}

#[must_use]
pub fn drives() -> Vec<Drive> {
    let drive = |tree: &Tree, total: u64, hidden: u64| Drive {
        name: DemoDisk.name(&tree.path(tree.root())),
        path: tree.path(tree.root()),
        total,
        free: total.saturating_sub(tree.size(tree.root()) + hidden),
    };
    vec![
        drive(&main_disk(), MAIN_TOTAL, NOT_IN_SCAN),
        drive(&photos_disk(), 2_000_398_934_016, 0),
    ]
}

fn main_disk() -> Tree {
    contents::build("/", MAIN)
}

fn photos_disk() -> Tree {
    contents::build(PHOTOS_PATH, PHOTOS)
}

fn disk_holding(path: &Path) -> Tree {
    if path.starts_with(PHOTOS_PATH) {
        photos_disk()
    } else {
        main_disk()
    }
}

fn time(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

pub struct DemoDisk;

impl Disk for DemoDisk {
    fn find(&self, path: &Path) -> Result<PathBuf, String> {
        let disk = disk_holding(path);
        disk.folder_at(path)
            .map(|folder| disk.path(folder))
            .ok_or_else(|| format!("{} isn't on the demo disk", path.display()))
    }

    fn is_folder(&self, path: &Path) -> Option<bool> {
        let disk = disk_holding(path);
        Some(disk.is_folder(disk.node_at(path)?))
    }

    fn folders_in(&self, folder: &Path) -> Vec<String> {
        let disk = disk_holding(folder);
        let inside = disk.folder_at(folder).map_or(&[][..], |f| disk.children(f));
        inside
            .iter()
            .filter(|&&node| disk.is_folder(node))
            .map(|&node| disk.name(node).to_string_lossy().into_owned())
            .collect()
    }

    fn name(&self, path: &Path) -> String {
        path.file_name().map_or_else(
            || "Macintosh HD".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    fn scan(&self, root: &Path, tree: &SharedTree) -> Result<Vec<PathBuf>, ScanError> {
        let disk = disk_holding(root);
        if let Some(folder) = disk.folder_at(root) {
            copy_slowly(&disk, folder, tree);
        }
        tree.lock().sort();
        Ok(Vec::new())
    }

    fn is_same_drive(&self, root: &Path, folder: &Path) -> bool {
        root.starts_with(PHOTOS_PATH) == folder.starts_with(PHOTOS_PATH)
    }

    fn space(&self, root: &Path) -> Option<Space> {
        disk::space(&drives(), root)
    }

    fn items(&self, root: &Path) -> Option<u64> {
        let disk = disk_holding(root);
        (disk.path(disk.root()) == root).then(|| disk.places() as u64)
    }

    fn apps_for(&self, _file: &Path) -> Vec<PathBuf> {
        let apps = ["Orchestra", "Cartographer", "Darkroom"];
        apps.map(|name| format!("/Applications/{name}.app").into())
            .to_vec()
    }

    fn now(&self) -> SystemTime {
        time(NOW)
    }
}

/// Level by level, as a real scan mostly goes.
fn copy_slowly(disk: &Tree, root: NodeId, tree: &SharedTree) {
    let folders = u32::try_from(disk.folders().count()).unwrap_or(u32::MAX);
    let pause = SCAN_TIME / folders.max(1);
    let mut waiting = VecDeque::from([(root, tree.lock().top())]);
    while let Some((from, to)) = waiting.pop_front() {
        if tree.is_stopped() {
            return;
        }
        thread::sleep(pause);
        let mut tree = tree.lock();
        for &node in disk.children(from) {
            if disk.is_folder(node) {
                waiting.push_back((node, tree.add_folder(to, disk.name(node))));
            } else {
                tree.copy_file(to, disk, node);
            }
        }
    }
}
