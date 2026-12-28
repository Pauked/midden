//! What is on the invented disks. Every name is made up, bar some films old
//! enough to be out of copyright.

use std::collections::HashMap;

use crate::cache::checksum;
use crate::tree::{FolderId, Tree};

const MB: u64 = 1_000_000;
/// Files take up whole blocks of a disk.
const BLOCK: u64 = 4096;

/// Some files in a folder: how many, their size in megabytes together, and
/// their name, where `#` is a number.
pub struct Files(&'static str, u64, u64, &'static str);

pub const MAIN: &[Files] = &[
    Files(
        "Applications/Darkroom.app/Contents",
        340,
        4_200,
        "module-#.dylib",
    ),
    Files(
        "Applications/Orchestra.app/Contents/Samples",
        180,
        21_500,
        "strings-#.wav",
    ),
    Files(
        "Applications/Orchestra.app/Contents",
        60,
        900,
        "plugin-#.bundle",
    ),
    Files(
        "Applications/Cartographer.app/Contents/Tiles",
        220,
        6_800,
        "tiles-#.pack",
    ),
    Files(
        "Applications/Ledger.app/Contents",
        45,
        310,
        "resource-#.bin",
    ),
    Files(
        "Applications/Sketchpad.app/Contents",
        90,
        1_450,
        "brush-#.asset",
    ),
    Files("Library/Audio/Loops", 260, 9_400, "loop-#.caf"),
    Files("Library/Caches", 70, 2_100, "cache-#.db"),
    Files("System/Library/Frameworks", 420, 11_200, "framework-#.tbd"),
    Files("System/Library/Fonts", 130, 1_300, "font-#.ttc"),
    Files("private/var/vm", 1, 8_590, "sleepimage"),
    Files("private/var/vm", 4, 4_295, "swapfile#"),
    Files(
        "Users/alex/Movies/Films",
        1,
        31_200,
        "Metropolis (1927).mkv",
    ),
    Files("Users/alex/Movies/Films", 1, 24_800, "Nosferatu (1922).mkv"),
    Files(
        "Users/alex/Movies/Films",
        1,
        19_600,
        "The General (1926).mkv",
    ),
    Files(
        "Users/alex/Movies/Films",
        1,
        12_300,
        "Safety Last! (1923).mkv",
    ),
    Files(
        "Users/alex/Movies/Films",
        1,
        9_700,
        "Sherlock Jr. (1924).mkv",
    ),
    Files(
        "Users/alex/Movies/Films",
        1,
        1_900,
        "A Trip to the Moon (1902).mkv",
    ),
    Files("Users/alex/Movies/Lisbon 2025", 38, 46_000, "clip-#.mov"),
    Files("Users/alex/Movies/Hebrides 2026", 24, 33_500, "clip-#.mov"),
    Files(
        "Users/alex/Movies/Lisbon 2025/Renders",
        6,
        14_200,
        "lisbon-v#.mov",
    ),
    Files(
        "Users/alex/Virtual Machines/Linux.vm",
        16,
        48_000,
        "disk-#.img",
    ),
    Files(
        "Users/alex/Virtual Machines/Old Windows.vm",
        12,
        37_000,
        "disk-#.img",
    ),
    Files(
        "Users/alex/Developer/lantern/target/debug/deps",
        620,
        17_800,
        "liblantern-#.rlib",
    ),
    Files(
        "Users/alex/Developer/lantern/target/debug/incremental",
        340,
        9_100,
        "unit-#.o",
    ),
    Files(
        "Users/alex/Developer/lantern/target/release/deps",
        280,
        4_600,
        "liblantern-#.rlib",
    ),
    Files("Users/alex/Developer/lantern/src", 24, 2, "part-#.rs"),
    Files(
        "Users/alex/Developer/tide-tables/target/debug/deps",
        410,
        11_300,
        "libtide-#.rlib",
    ),
    Files(
        "Users/alex/Developer/tide-tables/target/debug/incremental",
        190,
        5_200,
        "unit-#.o",
    ),
    Files(
        "Users/alex/Developer/garden-planner/node_modules",
        700,
        1_900,
        "package-#.js",
    ),
    Files(
        "Users/alex/Developer/garden-planner/.git/objects",
        90,
        640,
        "pack-#.pack",
    ),
    Files(
        "Users/alex/Developer/star-atlas/data",
        30,
        12_600,
        "catalogue-#.csv",
    ),
    Files(
        "Users/alex/Pictures/Photo Library/originals",
        780,
        41_000,
        "IMG_#.heic",
    ),
    Files(
        "Users/alex/Pictures/Photo Library/previews",
        780,
        6_300,
        "IMG_#.jpg",
    ),
    Files("Users/alex/Pictures/Scans", 60, 3_900, "scan-#.tiff"),
    Files("Users/alex/Music/Albums", 420, 14_500, "track-#.flac"),
    Files("Users/alex/Music/Demos", 48, 5_800, "take-#.wav"),
    Files("Users/alex/Downloads", 1, 6_100, "linux-desktop-arm64.iso"),
    Files(
        "Users/alex/Downloads",
        1,
        6_100,
        "linux-desktop-arm64 (1).iso",
    ),
    Files("Users/alex/Downloads", 1, 3_400, "map-of-everywhere.zip"),
    Files("Users/alex/Downloads", 75, 4_200, "download-#.pdf"),
    Files("Users/alex/Documents/Letters", 130, 90, "letter-#.pages"),
    Files("Users/alex/Documents/House", 85, 720, "survey-#.pdf"),
    Files("Users/alex/Documents/Talks", 22, 2_600, "slides-#.key"),
    Files(
        "Users/alex/Library/Containers/Containers.app",
        1,
        42_900,
        "containers.raw",
    ),
    Files(
        "Users/alex/Library/Application Support/Phone Backups/Phone",
        256,
        38_700,
        "backup-#",
    ),
    Files(
        "Users/alex/Library/Application Support/Phone Backups/Old Phone",
        180,
        22_400,
        "backup-#",
    ),
    Files(
        "Users/alex/Library/Application Support/Games/Starfall",
        64,
        27_300,
        "level-#.pak",
    ),
    Files(
        "Users/alex/Library/Application Support/Games/Kart Night",
        40,
        8_800,
        "track-#.pak",
    ),
    Files("Users/alex/Library/Caches/Browser", 310, 3_300, "f_#"),
    Files(
        "Users/alex/Library/Caches/Packages",
        150,
        7_200,
        "package-#.tar.gz",
    ),
];

/// What was different on the main disk when its saved scan was made, so that a
/// refresh has something to show. Each takes the place of the same files in
/// [`MAIN`], and none at all means they are new.
const MAIN_BEFORE: &[Files] = &[
    Files("Users/alex/Movies/Films", 0, 0, "Metropolis (1927).mkv"),
    Files("Users/alex/Documents/Talks", 0, 0, "slides-#.key"),
    Files(
        "Users/alex/Virtual Machines/Old Linux.vm",
        10,
        24_000,
        "disk-#.img",
    ),
    Files(
        "Users/alex/Developer/lantern/target/debug/deps",
        470,
        11_200,
        "liblantern-#.rlib",
    ),
    Files("Users/alex/Downloads", 0, 0, "linux-desktop-arm64 (1).iso"),
    Files(
        "Users/alex/Library/Containers/Containers.app",
        1,
        38_200,
        "containers.raw",
    ),
    Files(
        "Users/alex/Library/Caches/Packages",
        230,
        9_900,
        "package-#.tar.gz",
    ),
];

pub const PHOTOS: &[Files] = &[
    Files("2019/Iceland", 320, 64_000, "DSC_#.nef"),
    Files("2020/Garden", 180, 31_000, "DSC_#.nef"),
    Files("2021/Coast Path", 410, 88_000, "DSC_#.nef"),
    Files("2022/Night Skies", 520, 142_000, "sky-#.fit"),
    Files("2023/Alps", 460, 118_000, "DSC_#.nef"),
    Files("2024/Wildlife", 610, 176_000, "DSC_#.nef"),
    Files("2025/Lisbon", 380, 97_000, "DSC_#.nef"),
    Files("2026/Hebrides", 440, 121_000, "DSC_#.nef"),
    Files("Time-lapses/Harbour", 240, 72_000, "frame-#.tiff"),
    Files("Time-lapses/Storm", 160, 49_000, "frame-#.tiff"),
    Files("Exports/Prints", 90, 18_000, "print-#.tiff"),
    Files("Exports/Web", 350, 2_400, "web-#.jpg"),
    Files("Catalogue Backups", 14, 26_000, "catalogue-#.zip"),
];

pub fn main_disk_before() -> Tree {
    let is_same = |now: &&Files| {
        let mut before = MAIN_BEFORE.iter();
        !before.any(|before| (before.0, before.3) == (now.0, now.3))
    };
    let there = MAIN_BEFORE.iter().filter(|before| before.1 > 0);
    build("/", MAIN.iter().filter(is_same).chain(there))
}

pub fn build<'a>(root: &str, contents: impl IntoIterator<Item = &'a Files>) -> Tree {
    let mut tree = Tree::new(root);
    let mut folders: HashMap<String, FolderId> = HashMap::new();
    for Files(path, count, megabytes, name) in contents {
        let folder = add_folders(&mut tree, &mut folders, path);
        let sizes = sizes(&format!("{path}/{name}"), *count, megabytes * MB);
        for (number, size) in sizes.into_iter().enumerate() {
            let name = name.replace('#', &format!("{:04}", number + 1));
            let changed = changed(&format!("{path}/{name}"));
            let file = tree.add_file(folder, name, size);
            tree.set_modified(file, changed);
        }
    }
    tree.sort();
    tree
}

/// Finds a folder, adding it and any above it that are not there yet.
fn add_folders(tree: &mut Tree, known: &mut HashMap<String, FolderId>, path: &str) -> FolderId {
    if let Some(&folder) = known.get(path) {
        return folder;
    }
    let (parent, name) = match path.rsplit_once('/') {
        Some((above, name)) => (add_folders(tree, known, above), name),
        None => (tree.top(), path),
    };
    let folder = tree.add_folder(parent, name);
    known.insert(path.to_owned(), folder);
    folder
}

/// When a file was last changed: some time in the two years before the demo's
/// date, but always the same.
fn changed(name: &str) -> u64 {
    const TWO_YEARS: u64 = 2 * 365 * 24 * 60 * 60;
    let sum = checksum(name.as_bytes());
    super::LAST_SCAN - (sum ^ (sum >> 32)) % TWO_YEARS
}

/// Splits `total` unevenly between the files: a few large and many small, but
/// the same every time.
fn sizes(seed: &str, count: u64, total: u64) -> Vec<u64> {
    let shares: Vec<u64> = (0..count)
        .map(|number| {
            let sum = checksum(format!("{seed} {number}").as_bytes());
            // Stirred, as names that differ by one letter have close checksums.
            let luck = (sum ^ (sum >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 56;
            64 + luck * luck / 64
        })
        .collect();
    let all: u64 = shares.iter().sum();
    shares
        .iter()
        .map(|share| (total / all * share).next_multiple_of(BLOCK))
        .collect()
}
