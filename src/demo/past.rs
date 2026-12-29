//! The invented Mac's scans so far.

use std::path::Path;

use super::{HOME, LAST_SCAN, MAIN_TOTAL, NOT_IN_SCAN, PHOTOS_PATH, photos_disk};
use crate::disk::Space;
use crate::records::Record;
use crate::tree::Tree;

const DAY: u64 = 24 * 60 * 60;
const MB: u64 = 1_000_000;

/// Scans of the main disk: days before the last one, seconds, and how many
/// files and megabytes fewer there were.
const MAIN: [(u64, f64, u64, u64); 9] = [
    (117, 2.6, 912, 96_400),
    (96, 2.4, 688, 71_900),
    (75, 2.5, 540, 58_300),
    (61, 2.3, 731, 83_200),
    (44, 2.4, 402, 47_600),
    (30, 2.2, 298, 29_800),
    (16, 2.3, 121, 12_100),
    (7, 2.1, 164, 18_700),
    (0, 2.1, 0, 0),
];

/// `main` is the last scan of the main disk.
pub fn records(main: &Tree) -> Vec<Record> {
    let (files, bytes) = (main.files(), main.size(main.root()));
    let mut records: Vec<Record> = MAIN
        .iter()
        .map(|&(days, seconds, fewer, less)| {
            let bytes = bytes.saturating_sub(less * MB);
            let space = Space {
                total: MAIN_TOTAL,
                free: MAIN_TOTAL.saturating_sub(bytes + NOT_IN_SCAN),
            };
            Record {
                space: Some(space),
                ..record("/", days, seconds, files.saturating_sub(fewer), bytes)
            }
        })
        .collect();
    let photos = photos_disk();
    let (files, bytes) = (photos.files(), photos.size(photos.root()));
    records.extend([
        record(PHOTOS_PATH, 58, 4.8, files - files / 9, bytes - bytes / 8),
        record(PHOTOS_PATH, 12, 5.1, files, bytes),
        Record {
            is_stopped: true,
            ..record(PHOTOS_PATH, 3, 1.4, files / 4, bytes / 5)
        },
    ]);
    let developer = Path::new(HOME).join("Developer");
    if let Some(folder) = main.folder_at(&developer) {
        let bytes = main.size(folder);
        records.push(record(&developer.to_string_lossy(), 21, 0.4, 610, bytes));
    }
    records.sort_by_key(|record| record.time);
    records
}

fn record(root: &str, days_before: u64, seconds: f64, files: u64, bytes: u64) -> Record {
    Record {
        root: root.into(),
        // Not all at the same time of day.
        time: LAST_SCAN - days_before * DAY + days_before * 1_270 % 20_000,
        seconds,
        files,
        bytes,
        unreadable: 0,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        is_stopped: false,
        space: None,
    }
}
