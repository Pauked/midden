//! Works out which folder is meant by what has been typed so far.

use std::path::{Path, PathBuf};

use crate::tree::{NodeId, Tree};

#[derive(Debug, PartialEq, Eq)]
pub struct Query {
    /// The folder whose contents could finish what was typed.
    pub folder: PathBuf,
    /// The start, or any part, of a name in it.
    pub part: String,
    /// The whole path typed, or `None` for just a name, which could be anywhere.
    pub path: Option<PathBuf>,
}

impl Query {
    /// `~` means `home`, and a name with no `/` is looked for there first.
    #[must_use]
    pub fn new(text: &str, home: &Path) -> Self {
        let text = text.trim_start();
        let typed = match text.strip_prefix('~') {
            Some("") => format!("{}/", home.display()),
            Some(rest) if rest.starts_with('/') => format!("{}{rest}", home.display()),
            _ => text.to_owned(),
        };
        match typed.rsplit_once('/') {
            Some((folder, part)) if typed.starts_with('/') => Self {
                folder: PathBuf::from(if folder.is_empty() { "/" } else { folder }),
                part: part.to_owned(),
                path: Some(PathBuf::from(&typed)),
            },
            _ => Self {
                folder: home.to_owned(),
                part: typed,
                path: None,
            },
        }
    }
}

/// How well a name fits what was typed, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Whole,
    Start,
    Within,
}

fn fit(name: &str, part: &str) -> Option<Fit> {
    let (name, part) = (name.to_lowercase(), part.to_lowercase());
    match name.find(&part)? {
        0 if name.len() == part.len() => Some(Fit::Whole),
        0 => Some(Fit::Start),
        _ => Some(Fit::Within),
    }
}

/// The names that fit, best first and then by name. Hidden folders are left out
/// until a dot is typed.
#[must_use]
pub fn matching<'a>(names: &'a [String], part: &str) -> Vec<&'a str> {
    let mut found: Vec<(Fit, String, &str)> = names
        .iter()
        .filter(|name| !name.starts_with('.') || part.starts_with('.'))
        .filter_map(|name| Some((fit(name, part)?, name.to_lowercase(), name.as_str())))
        .collect();
    found.sort();
    found.into_iter().map(|(_, _, name)| name).collect()
}

/// The folders in a scan whose names fit, best first and then largest.
#[must_use]
pub fn matching_in_scan(tree: &Tree, part: &str, most: usize) -> Vec<NodeId> {
    if part.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(Fit, NodeId)> = tree
        .folders()
        .filter_map(|id| Some((fit(&tree.name(id).to_string_lossy(), part)?, id)))
        .collect();
    found.sort_by(|&(a_fit, a), &(b_fit, b)| {
        a_fit.cmp(&b_fit).then_with(|| tree.largest_first(a, b))
    });
    found.into_iter().take(most).map(|(_, id)| id).collect()
}
