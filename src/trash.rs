//! What may be moved to the Trash. macOS has its own rules as well; these stop
//! what it would allow but nobody would want.

use std::path::{Component, Path, PathBuf};

use eframe::egui::{Id, Modal, Ui};

use crate::size;
use crate::tree::{NodeId, Tree};

/// Folders of the system, which are refused with everything in them.
const SYSTEM: [&str; 10] = [
    "/System", "/bin", "/sbin", "/usr", "/private", "/etc", "/var", "/tmp", "/dev", "/cores",
];
/// Refused themselves, but not what is in them.
const SHARED: [&str; 7] = [
    "/Applications",
    "/Applications/Utilities",
    "/Library",
    "/Users",
    "/Users/Shared",
    "/Volumes",
    "/opt",
];
/// The same, in the home folder.
const HOME: [&str; 9] = [
    "Applications",
    "Desktop",
    "Documents",
    "Downloads",
    "Library",
    "Movies",
    "Music",
    "Pictures",
    "Public",
];
/// Where macOS keeps things for itself at the top of a drive.
const DRIVE: [&str; 4] = [
    ".DocumentRevisions-V100",
    ".Spotlight-V100",
    ".TemporaryItems",
    ".fseventsd",
];

const MOST_NAMED: usize = 5;

/// Asks before anything is moved.
pub struct Question {
    pub paths: Vec<PathBuf>,
    title: String,
    /// The largest of them.
    lines: Vec<String>,
    holds: String,
}

impl Question {
    #[must_use]
    pub fn new(tree: &Tree, nodes: &[NodeId], scanned: Option<&str>) -> Self {
        let size = size::format(nodes.iter().map(|&node| tree.size(node)).sum());
        let files: u64 = nodes.iter().map(|&node| tree.files_in(node)).sum();
        let mut holds = if nodes.iter().any(|&node| tree.is_folder(node)) || nodes.len() > 1 {
            format!("{size} in {} files", size::count(files))
        } else {
            size
        };
        // It may hold more by now.
        if let Some(date) = scanned {
            holds = format!("{holds}, when scanned {date}");
        }
        Self {
            paths: nodes.iter().map(|&node| tree.path(node)).collect(),
            title: format!("Move {} to the Trash?", name_them(tree, nodes)),
            lines: name_largest(tree, nodes),
            holds,
        }
    }

    /// The answer, once there is one.
    pub fn draw(&self, ui: &Ui) -> Option<bool> {
        let modal = Modal::new(Id::unique("trash")).show(ui.ctx(), |ui| {
            ui.set_width(440.0_f32.min(ui.ctx().content_rect().width() - 40.0));
            ui.heading(&self.title);
            for line in &self.lines {
                ui.label(line);
            }
            ui.add_space(6.0);
            ui.label(&self.holds);
            ui.add_space(6.0);
            ui.weak("The space comes back when you empty the Trash.");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let cancel = ui.button("Cancel").clicked();
                let agree = ui.button("Move to Trash").clicked();
                (cancel || agree).then_some(agree)
            })
            .inner
        });
        let closes = modal.should_close();
        modal.inner.or(closes.then_some(false))
    }
}

fn name_them(tree: &Tree, nodes: &[NodeId]) -> String {
    match nodes {
        &[node] => format!("“{}”", tree.name(node).to_string_lossy()),
        _ => format!("{} items", size::count(nodes.len() as u64)),
    }
}

/// The path of each, up to [`MOST_NAMED`], and how many more there are.
fn name_largest(tree: &Tree, nodes: &[NodeId]) -> Vec<String> {
    let path = |&node: &NodeId| tree.path(node).display().to_string();
    if let [node] = nodes {
        return vec![path(node)];
    }
    let with_size =
        |node: &NodeId| format!("{}  ·  {}", path(node), size::format(tree.size(*node)));
    let (named, rest) = nodes.split_at(nodes.len().min(MOST_NAMED));
    let bytes: u64 = rest.iter().map(|&node| tree.size(node)).sum();
    let count = size::count(rest.len() as u64);
    let more = (!rest.is_empty()).then(|| format!("and {count} more  ·  {}", size::format(bytes)));
    named.iter().map(with_size).chain(more).collect()
}

/// Why something can't be moved to the Trash, if it can't.
#[must_use]
pub fn refusal(path: &Path, scanned: &Path, home: &Path) -> Option<&'static str> {
    let names = || path.components().map(Component::as_os_str);
    let is_any = |list: &[&str]| list.iter().any(|&other| path == Path::new(other));
    if names().any(|name| name == ".Trash" || name == ".Trashes") {
        return Some("it is in the Trash already");
    }
    let is_drive = path
        .parent()
        .is_none_or(|above| above == Path::new("/Volumes"));
    if is_drive {
        return Some("it is a whole drive");
    }
    if path == scanned {
        return Some("it is the folder that was scanned");
    }
    if home.starts_with(path) {
        return Some("your home folder is there");
    }
    let is_system = SYSTEM.iter().any(|folder| path.starts_with(folder))
        || names().any(|name| DRIVE.iter().any(|&own| name == own));
    if is_system {
        return Some("it belongs to macOS");
    }
    // Everything directly in a Library is a place that apps expect to find.
    let is_library = |above: &Path| above == Path::new("/Library") || above == home.join("Library");
    let is_expected = is_any(&SHARED)
        || HOME.iter().any(|name| path == home.join(name))
        || path.parent().is_some_and(is_library);
    is_expected.then_some("macOS and your apps expect it to be there")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::refusal;

    fn is_refused(path: &str) -> bool {
        refusal(Path::new(path), Path::new("/"), Path::new("/Users/sam")).is_some()
    }

    #[test]
    fn refuses_what_a_mac_needs() {
        for path in [
            "/",
            "/Volumes/Photos",
            "/Volumes/Photos/.fseventsd",
            "/System/Library/Fonts",
            "/usr/local/bin",
            "/private/var/vm/sleepimage",
            "/Applications",
            "/Library/Fonts",
            "/Users",
            "/Users/sam",
            "/Users/sam/Documents",
            "/Users/sam/Library",
            "/Users/sam/Library/Caches",
            "/Users/sam/.Trash/old",
            "/Volumes/Photos/.Trashes/501/old",
        ] {
            assert!(is_refused(path), "allowed {path}");
        }
    }

    #[test]
    fn allows_what_is_yours() {
        for path in [
            "/Applications/Darkroom.app",
            "/Users/sam/Developer",
            "/Users/sam/Documents/old",
            "/Users/sam/Library/Caches/some.app",
            "/Volumes/Photos/2019",
            // Only like the name of something refused.
            "/Users/sammy/old",
            "/Volumes/Photos/System",
        ] {
            assert!(!is_refused(path), "refused {path}");
        }
    }

    #[test]
    fn refuses_the_folder_that_was_scanned() {
        let scanned = Path::new("/Users/sam/Developer");
        let home = Path::new("/Users/sam");
        assert!(refusal(scanned, scanned, home).is_some());
        assert!(refusal(&scanned.join("target"), scanned, home).is_none());
    }
}
