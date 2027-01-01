//! The help window: a few short pages, each for a question that the window
//! itself doesn't answer.

use eframe::egui::{Grid, Id, Label, Modal, ScrollArea, Ui, vec2};

use crate::bottom_row;
use crate::words;

const WIDTH: f32 = 560.0;
const HEIGHT: f32 = 340.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Map,
    Finding,
    Space,
    Trash,
    Kept,
}

enum Part {
    Text(&'static str),
    /// What to do or type, and what that does.
    Table(&'static [(&'static str, &'static str)]),
}

impl Topic {
    pub const ALL: [Self; 5] = [
        Self::Map,
        Self::Finding,
        Self::Space,
        Self::Trash,
        Self::Kept,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Map => "The Map",
            Self::Finding => "Finding Files",
            Self::Space => "Sizes and Space",
            Self::Trash => "Moving to Trash",
            Self::Kept => "What Is Kept",
        }
    }

    fn parts(self) -> &'static [Part] {
        match self {
            Self::Map => MAP,
            Self::Finding => FINDING,
            Self::Space => SPACE,
            Self::Trash => TRASH,
            Self::Kept => KEPT,
        }
    }
}

const MAP: &[Part] = &[
    Part::Text(
        "Every block is a file or a folder, and the bigger it is, the more space it takes up. What is in a folder is drawn inside it.",
    ),
    Part::Table(&[
        ("Click", "Select it"),
        ("Double-click a folder", "Show that folder on its own"),
        ("Click with two fingers", "Open it, copy its path and more"),
        ("Rest on a block", "See its size, share and date"),
        ("Swipe with two fingers", "Go back or forward"),
        ("Click a folder in the path", "Go up to it"),
    ]),
    Part::Text(
        "Colours show how many folders deep something is, how big it is or what kind of file it is. Command-J changes between them, and the key is under the map.",
    ),
    Part::Text(
        "Scan Again, beside the date of the scan, reads the whole drive or folder again. Rest on it to see how long that took last time. The map stays until the new one is ready.",
    ),
    Part::Text(
        "To scan only one folder again, click it with two fingers and pick Scan This Folder Again. The date of the whole scan stays, with the folder's beside it. One that has gone is taken off the map.",
    ),
    Part::Text(
        "A red strip across the top says what went wrong. If something isn't on the disk any more, it has a button to scan the folder it was in.",
    ),
    Part::Text(
        "After a refresh, Changes above the list shows what is new, gone, bigger or smaller since the scan before. A folder with many small changes is listed as one: open it to see them. Anything only moved or renamed is left out.",
    ),
    Part::Text(
        "The size, share and date can stay in sight instead: tick Details above the list in Settings. A box about everything that was scanned is over them.",
    ),
];

const PATTERNS: &[(&str, &str)] = &[
    ("readme", "\"readme\" anywhere in the name"),
    ("holiday 2025", "Both words, in any order"),
    (".mkv .mp4", "Either ending"),
    ("holiday .jpg", "The word and the ending"),
    ("film*.mkv", "Starts with \"film\", ends with \".mkv\""),
    ("film*", "Starts with \"film\""),
    ("unit?.pas", "Any one character in place of the ?"),
    ("\"my film\"", "A name with that space in it"),
];

const FINDING: &[Part] = &[
    Part::Text(
        "Command-F looks for names in the folder on show and everything below it. Capitals make no difference, but accents do.",
    ),
    Part::Table(PATTERNS),
    Part::Text(
        "A folder that matches counts in full. The list has the 1,000 largest, and the total is of everything found.",
    ),
    Part::Text(
        "Only These leaves everything else off the map. Return goes down to the list, Up goes back through earlier searches, and Escape puts the search away.",
    ),
];

const SPACE: &[Part] = &[
    Part::Text(
        "While a drive is scanned, the blue bar across the top fills up, and says how many of its files and folders have been read and about how long is left. Stop at the end of it (Command-.) gives up: after a refresh the old map stays.",
    ),
    Part::Text(
        "A whole drive also shows its free space, and \"Not in this scan\": space in use that the scan didn't find. That is snapshots, other volumes that share the disk, and folders midden may not read.",
    ),
    Part::Text(
        "To let it read more of them, turn midden on in System Settings > Privacy & Security > Full Disk Access, then scan again.",
    ),
    Part::Text(
        "Sizes are the space used on disk. A file or folder with several hard links is counted once, where the scan first comes across it: in an old Time Machine backup, what didn't change is in only one of the dates. But copies that share space are each counted in full, so removing one may free less than it says.",
    ),
    Part::Text(
        "A folder that is only in the cloud, in Dropbox, iCloud Drive and the like, is shown empty, as nothing in it is on this Mac. midden doesn't open it, so nothing is fetched. Files you have downloaded count in full.",
    ),
    Part::Text(
        "One scan holds up to about 4.3 billion files and folders. Past that it stops, says so, and shows what it found.",
    ),
];

const TRASH: &[Part] = &[
    Part::Text(
        "midden never deletes anything. It only moves things to the Trash, and only after asking. The space is free once you empty the Trash in the Finder, and until then you can put things back.",
    ),
    Part::Text(
        "It won't move a whole drive, your home folder or the usual folders in it, anything that belongs to macOS, or anything that has changed since the scan.",
    ),
];

const KEPT: &[Part] = &[
    Part::Text("All of this stays on this Mac. midden sends nothing anywhere."),
    Part::Table(&[
        (
            "Settings, favourites, searches, scan history",
            "~/Library/Application Support/midden",
        ),
        ("The latest scans", "~/Library/Caches/midden"),
        ("A log of what midden did", "~/Library/Logs/midden"),
    ]),
    Part::Text(
        "A scan is kept so that it can be shown again without waiting, with a list of what had changed since the one before. The yellow bar across the top says how old it is, and clicking it scans again. The last ten folders are kept.",
    ),
    Part::Text(
        "Scan History lists the last 1,000 scans: when, how long each took, and what it came to. Click the date at the top right of the map to see it, or press Shift-Command-Y. Pick one drive or folder to see how its size has changed. It has no names in it but those of the folders you scanned.",
    ),
    Part::Text(
        "If a drive fails, a scan may be the only list of what was on it. To keep one in a file of your own, type \"midden scan\" in Terminal, then the drive, \"--to\" and the file. After that \"midden compare\", the file and a backup lists what is in only one of them. The page on using midden, on GitHub, has examples.",
    ),
    Part::Text(
        "The scans and the log hold the names of your files and folders. You can delete them at any time.",
    ),
];

/// `true` once it should close.
pub fn draw(ui: &Ui, topic: &mut Topic) -> bool {
    let modal = Modal::new(Id::unique("help")).show(ui.ctx(), |ui| {
        let screen = ui.ctx().content_rect().size();
        ui.set_width(WIDTH.min(screen.x - 60.0));
        ui.heading("midden Help");
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for each in Topic::ALL {
                let name = words::localised(each.name());
                ui.selectable_value(topic, each, name);
            }
        });
        ui.separator();
        // One height for every page, so that the window keeps still.
        let height = HEIGHT.min(screen.y - 170.0).max(80.0);
        ScrollArea::vertical()
            .id_salt(topic.name())
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| page(ui, *topic));
        bottom_row::close(ui)
    });
    modal.inner || modal.should_close()
}

fn page(ui: &mut Ui, topic: Topic) {
    ui.spacing_mut().item_spacing.y = 10.0;
    for part in topic.parts() {
        match part {
            Part::Text(text) => {
                ui.add(Label::new(words::localised(text)).wrap());
            }
            Part::Table(rows) => {
                Grid::new(topic.name())
                    .num_columns(2)
                    .spacing(vec2(24.0, 6.0))
                    .show(ui, |ui| {
                        for (left, right) in *rows {
                            ui.strong(*left);
                            ui.label(*right);
                            ui.end_row();
                        }
                    });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PATTERNS;
    use crate::find::Pattern;

    /// What each example finds, and what it doesn't.
    const NAMES: [(&str, &str); 8] = [
        ("My README.txt", "read.txt"),
        ("2025 Holiday", "holiday"),
        ("a.MP4", "mp4"),
        ("Holiday 3.jpg", "holiday.png"),
        ("Film 2.mkv", "my film.mkv"),
        ("films", "my films"),
        ("Unit1.pas", "Unit12.pas"),
        ("See my film", "film my"),
    ];

    #[test]
    fn the_examples_do_what_it_says() {
        assert_eq!(PATTERNS.len(), NAMES.len());
        for (&(text, _), (found, other)) in PATTERNS.iter().zip(NAMES) {
            let finds = |name: &str| {
                let pattern = Pattern::new(text);
                pattern.is_some_and(|pattern| pattern.matches(name.as_ref()))
            };
            assert!(finds(found), "{text} should find {found}");
            assert!(!finds(other), "{text} should not find {other}");
        }
    }
}
