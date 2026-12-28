//! What the colours of the map mean: how deep, how big or what kind.

use eframe::egui::Color32;
use serde::{Deserialize, Serialize};

use crate::tree::{NodeId, Tree};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColourBy {
    /// How many folders deep, as SpaceMonger had it.
    #[default]
    Level,
    Size,
    Kind,
}

impl ColourBy {
    pub const ALL: [Self; 3] = [Self::Level, Self::Size, Self::Kind];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Level => "Level",
            Self::Size => "Size",
            Self::Kind => "Kind",
        }
    }

    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Level => Self::Size,
            Self::Size => Self::Kind,
            Self::Kind => Self::Level,
        }
    }
}

const fn rgb(red: u8, green: u8, blue: u8) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

/// One colour for each level, then round again.
const LEVELS: [Color32; 8] = [
    rgb(255, 127, 127),
    rgb(255, 191, 127),
    rgb(255, 255, 0),
    rgb(127, 255, 127),
    rgb(127, 255, 255),
    rgb(191, 191, 255),
    rgb(191, 191, 191),
    rgb(255, 127, 255),
];
const LEVEL_NAMES: [&str; LEVELS.len()] =
    ["Level 1", "2", "3", "4", "5", "6", "7", "8, then repeats"];
/// Folders, when the colours are about files.
const FOLDER: Color32 = rgb(205, 205, 205);

/// Files of at least so many bytes, cool to hot.
const SIZES: [(u64, &str, Color32); 7] = [
    (1_000_000_000_000, "1 TB or more", rgb(205, 130, 255)),
    (100_000_000_000, "100 GB", rgb(255, 125, 205)),
    (10_000_000_000, "10 GB", rgb(255, 110, 110)),
    (1_000_000_000, "1 GB", rgb(255, 175, 95)),
    (100_000_000, "100 MB", rgb(255, 235, 100)),
    (10_000_000, "10 MB", rgb(140, 230, 150)),
    (0, "Less", rgb(150, 200, 255)),
];

struct Kind {
    name: &'static str,
    colour: Color32,
    /// The ends of file names, in lower case and in order, to be quick to look
    /// through.
    endings: &'static [&'static str],
}

const OTHER: (&str, Color32) = ("Other", rgb(170, 170, 185));
const KINDS: [Kind; 6] = [
    Kind {
        name: "Video",
        colour: rgb(255, 135, 135),
        endings: &[
            "avi", "m2ts", "m4v", "mkv", "mov", "mp4", "mpg", "ts", "webm", "wmv",
        ],
    },
    Kind {
        name: "Pictures",
        colour: rgb(140, 230, 150),
        endings: &[
            "arw", "bmp", "cr2", "cr3", "dng", "gif", "heic", "ico", "jpeg", "jpg", "nef", "png",
            "psd", "raf", "svg", "tif", "tiff", "webp",
        ],
    },
    Kind {
        name: "Audio",
        colour: rgb(255, 235, 100),
        endings: &[
            "aac", "aif", "aiff", "caf", "flac", "m4a", "mp3", "ogg", "opus", "wav",
        ],
    },
    Kind {
        name: "Archives and disk images",
        colour: rgb(255, 180, 100),
        endings: &[
            "7z",
            "bz2",
            "dmg",
            "gz",
            "img",
            "ipa",
            "iso",
            "pkg",
            "qcow2",
            "rar",
            "raw",
            "sparseimage",
            "tar",
            "tgz",
            "vdi",
            "vmdk",
            "xz",
            "zip",
            "zst",
        ],
    },
    Kind {
        name: "Documents",
        colour: rgb(130, 220, 240),
        endings: &[
            "csv", "doc", "docx", "epub", "html", "json", "key", "md", "numbers", "pages", "pdf",
            "ppt", "pptx", "txt", "xls", "xlsx", "xml",
        ],
    },
    Kind {
        name: "Code and build files",
        colour: rgb(200, 170, 255),
        endings: &[
            "a",
            "asm",
            "bat",
            "bdsproj",
            "bin",
            "bpg",
            "bpi",
            "bpk",
            "bpl",
            "c",
            "cc",
            "class",
            "cmd",
            "cpp",
            "cs",
            "csproj",
            "css",
            "cxx",
            "d",
            "dart",
            "dcp",
            "dcr",
            "dcu",
            "dcuil",
            "dfm",
            "dll",
            "dof",
            "dpk",
            "dpr",
            "dproj",
            "dylib",
            "ex",
            "exe",
            "exs",
            "fmx",
            "fs",
            "go",
            "groupproj",
            "h",
            "hpp",
            "hs",
            "hxx",
            "inc",
            "jar",
            "java",
            "js",
            "jsx",
            "kt",
            "less",
            "lfm",
            "lib",
            "lpi",
            "lpr",
            "lrs",
            "lua",
            "m",
            "map",
            "mm",
            "node",
            "o",
            "obj",
            "pack",
            "pas",
            "pdb",
            "php",
            "pl",
            "pp",
            "ps1",
            "py",
            "pyc",
            "rb",
            "rc",
            "rcgu",
            "res",
            "rlib",
            "rmeta",
            "rs",
            "s",
            "sass",
            "scala",
            "scss",
            "sh",
            "sln",
            "so",
            "sql",
            "swift",
            "tsx",
            "vb",
            "vue",
            "wasm",
            "xfm",
            "zig",
            "zsh",
        ],
    },
];

/// The colour of things this many folders deep.
#[must_use]
pub fn level(depth: usize) -> Color32 {
    LEVELS[depth % LEVELS.len()]
}

#[must_use]
pub fn of(tree: &Tree, node: NodeId, depth: usize, by: ColourBy) -> Color32 {
    match by {
        ColourBy::Level => level(depth),
        _ if tree.is_folder(node) => FOLDER,
        ColourBy::Size => {
            let size = tree.size(node);
            let found = SIZES.iter().find(|&&(least, ..)| size >= least);
            found.map_or(FOLDER, |&(.., colour)| colour)
        }
        ColourBy::Kind => kind(&tree.name(node).to_string_lossy()).1,
    }
}

/// The colour of several items too small to show one by one, by the largest file
/// among them.
#[must_use]
pub fn of_several(tree: &Tree, largest: NodeId, depth: usize, by: ColourBy) -> Color32 {
    let inside = |&node: &NodeId| {
        let children = tree.children(node).iter().copied();
        children.max_by_key(|&child| tree.size(child))
    };
    let file = match by {
        ColourBy::Level => largest,
        ColourBy::Size | ColourBy::Kind => std::iter::successors(Some(largest), inside)
            .last()
            .unwrap_or(largest),
    };
    of(tree, file, depth, by)
}

/// What each colour means. Levels count from the top of the scan.
#[must_use]
pub fn legend(by: ColourBy) -> Vec<(&'static str, Color32)> {
    match by {
        ColourBy::Level => LEVEL_NAMES.into_iter().zip(LEVELS).collect(),
        ColourBy::Size => SIZES
            .iter()
            .map(|&(_, name, colour)| (name, colour))
            .collect(),
        ColourBy::Kind => {
            let kinds = KINDS.iter().map(|kind| (kind.name, kind.colour));
            kinds.chain([OTHER]).collect()
        }
    }
}

fn kind(name: &str) -> (&'static str, Color32) {
    let ending = name
        .rsplit_once('.')
        .map(|(_, ending)| ending.to_lowercase());
    let found = ending.and_then(|ending| {
        let mut kinds = KINDS.iter();
        kinds.find(|kind| kind.endings.binary_search(&ending.as_str()).is_ok())
    });
    found.map_or(OTHER, |kind| (kind.name, kind.colour))
}

#[cfg(test)]
mod tests {
    use super::{ColourBy, KINDS, kind, legend, level, of, of_several};
    use crate::tree::Tree;

    #[test]
    fn a_file_is_known_by_the_end_of_its_name() {
        assert_eq!(kind("Holiday.MOV").0, "Video");
        assert_eq!(kind("archive.tar.gz").0, "Archives and disk images");
        assert_eq!(kind("libserde-1a2b.rlib").0, "Code and build files");
        for name in [
            "Main.PAS",
            "Main.dfm",
            "Main.dcu",
            "main.go",
            "Main.java",
            "site.css",
        ] {
            assert_eq!(kind(name).0, "Code and build files", "{name}");
        }
        assert_eq!(kind("mp4").0, "Other");
        assert_eq!(kind("notes.").0, "Other");
    }

    #[test]
    fn small_items_together_go_by_the_largest_file_in_them() {
        let mut tree = Tree::new("/disk");
        let build = tree.add_folder(tree.top(), "build");
        tree.add_file(build, "notes.txt", 5);
        let library = tree.add_file(build, "a.rlib", 50);
        assert_eq!(
            of_several(&tree, build.node(), 1, ColourBy::Kind),
            of(&tree, library, 2, ColourBy::Kind)
        );
        assert_eq!(
            of_several(&tree, build.node(), 1, ColourBy::Level),
            level(1)
        );
    }

    #[test]
    fn endings_are_in_order() {
        for kind in KINDS {
            assert!(kind.endings.is_sorted(), "{}", kind.name);
        }
    }

    #[test]
    fn no_ending_is_two_kinds() {
        let mut all: Vec<&str> = KINDS
            .iter()
            .flat_map(|kind| kind.endings)
            .copied()
            .collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    #[test]
    fn the_key_to_levels_starts_with_what_is_at_the_top() {
        let legend = legend(ColourBy::Level);
        assert_eq!(legend.first(), Some(&("Level 1", level(0))));
        assert_eq!(legend.last(), Some(&("8, then repeats", level(7))));
        assert_eq!(level(8), level(0));
    }

    #[test]
    fn bigger_files_are_hotter_and_every_colour_is_explained() {
        let mut tree = Tree::new("/disk");
        let small = tree.add_file(tree.top(), "small", 5);
        let big = tree.add_file(tree.top(), "big", 2_000_000_000_000);
        let colour = |node| of(&tree, node, 1, ColourBy::Size);
        let legend = legend(ColourBy::Size);
        assert_eq!(legend.first(), Some(&("1 TB or more", colour(big))));
        assert_eq!(legend.last(), Some(&("Less", colour(small))));
        let film = tree.add_file(tree.top(), "film", 40_000_000_000);
        let backup = tree.add_file(tree.top(), "backup", 400_000_000_000);
        let colours = [small, film, backup, big].map(|node| of(&tree, node, 1, ColourBy::Size));
        for (index, colour) in colours.iter().enumerate() {
            assert!(
                !colours[..index].contains(colour),
                "two sizes look the same"
            );
        }
    }
}
