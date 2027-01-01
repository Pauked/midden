//! What to do about something on the map that isn't on the disk any more.

use std::path::{Path, PathBuf};

use super::Session;
use crate::date;
use crate::disk::Disk;
use crate::problem::{Again, Problem, name};

impl Session {
    /// Says that something on the map isn't there, and offers a scan to put the
    /// map right.
    pub fn show_missing(&mut self, path: &Path) {
        let problem = self.missing(path);
        self.show_problem(problem);
    }

    fn missing(&self, path: &Path) -> Problem {
        if self.is_disconnected() {
            return self.disconnected();
        }
        let missing = name(path);
        let scanned = self.parts.holding(path).map(|part| part.time);
        let was = path.parent().zip(scanned.or(self.scanned_at));
        let was = was.map(|(folder, time)| {
            let (folder, date) = (self.name_of(folder), date::format(time, self.disk.now()));
            format!(". It was in {folder} when this was scanned on {date}")
        });
        Problem {
            text: format!("{missing} isn't there any more{}", was.unwrap_or_default()),
            again: self.nearest_there(path),
        }
    }

    /// The folder nearest to something that has gone that is still there, to
    /// scan again.
    pub(super) fn nearest_there(&self, path: &Path) -> Option<Again> {
        let above = path.ancestors().skip(1);
        let mut above = above.take_while(|folder| folder.starts_with(&self.root));
        let folder = above.find(|folder| self.disk.is_folder(folder) == Some(true))?;
        Some(Again {
            folder: folder.to_owned(),
            name: self.name_of(folder),
        })
    }

    /// Whether what was scanned isn't there at all.
    pub(super) fn is_disconnected(&self) -> bool {
        !self.disk.is_connected(&self.root)
    }

    pub(super) fn disconnected(&self) -> Problem {
        let text = format!(
            "{} isn't there: it may be a drive that isn't connected. The map is from when it was",
            self.name
        );
        text.into()
    }

    fn name_of(&self, folder: &Path) -> String {
        match folder == self.root {
            true => self.name.clone(),
            false => name(folder),
        }
    }
}

/// The highest folder holding `path` that has gone, or `path` itself. `None` if
/// it is there, or if that can't be told for certain: the folder it was in must
/// be readable, and the drive connected.
pub(super) fn what_has_gone(disk: &dyn Disk, root: &Path, path: &Path) -> Option<PathBuf> {
    let below = path.ancestors().take_while(|folder| *folder != root);
    let gone = below.filter(|folder| disk.has_gone(folder)).last()?;
    // Asked last, as it could have been unplugged in the meantime.
    (disk.is_connected(root)).then(|| gone.to_owned())
}
