//! The folders that have been scanned again by themselves since the whole scan
//! they are part of, and when.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::cache::take;

const MAGIC: &[u8; 15] = b"midden parts 1\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub path: PathBuf,
    pub time: SystemTime,
}

/// From the one scanned first to the one scanned last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parts(Vec<Part>);

impl Parts {
    /// Adds one just scanned, which takes the place of any inside it.
    pub fn add(&mut self, path: PathBuf, time: SystemTime) {
        self.0.retain(|part| !part.path.starts_with(&path));
        self.0.push(Part { path, time });
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The one scanned last.
    #[must_use]
    pub fn last(&self) -> Option<&Part> {
        self.0.last()
    }

    /// The newest scan that all of `folder` is in, if it is one of these.
    #[must_use]
    pub fn holding(&self, folder: &Path) -> Option<&Part> {
        let mut newest_first = self.0.iter().rev();
        newest_first.find(|part| folder.starts_with(&part.path))
    }

    /// Those somewhere inside `folder`.
    pub fn inside(&self, folder: &Path) -> impl Iterator<Item = &Part> {
        let inside = move |part: &&Part| part.path != folder && part.path.starts_with(folder);
        self.0.iter().filter(inside)
    }

    #[must_use]
    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        for Part { path, time } in &self.0 {
            let since_1970 = time.duration_since(UNIX_EPOCH).unwrap_or_default();
            let path = path.as_os_str().as_bytes();
            bytes.extend(since_1970.as_secs().to_le_bytes());
            bytes.extend((path.len() as u64).to_le_bytes());
            bytes.extend(path);
        }
        bytes
    }

    /// `None` if it is damaged.
    #[must_use]
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let mut rest = bytes.strip_prefix(MAGIC)?;
        let mut parts = Vec::new();
        while !rest.is_empty() {
            let seconds = u64::from_le_bytes(take(&mut rest)?);
            let length = usize::try_from(u64::from_le_bytes(take(&mut rest)?)).ok()?;
            let (path, after) = rest.split_at_checked(length)?;
            rest = after;
            parts.push(Part {
                path: OsStr::from_bytes(path).into(),
                time: UNIX_EPOCH.checked_add(Duration::from_secs(seconds))?,
            });
        }
        Some(Self(parts))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::{Duration, UNIX_EPOCH};

    use super::Parts;

    fn parts(folders: &[&str]) -> Parts {
        let mut parts = Parts::default();
        for (seconds, folder) in (1..).zip(folders) {
            parts.add(folder.into(), UNIX_EPOCH + Duration::from_secs(seconds));
        }
        parts
    }

    fn names(parts: &Parts) -> Vec<&Path> {
        parts.0.iter().map(|part| part.path.as_path()).collect()
    }

    #[test]
    fn a_newer_scan_takes_the_place_of_those_inside_it() {
        let parts = parts(&["/disk/films/old", "/disk/music", "/disk/films"]);
        assert_eq!(
            names(&parts),
            [Path::new("/disk/music"), Path::new("/disk/films")]
        );
    }

    #[test]
    fn the_newest_scan_of_a_folder_is_found() {
        let parts = parts(&["/disk/films", "/disk/films/old"]);
        let holding = |path| parts.holding(Path::new(path)).map(|part| &*part.path);
        assert_eq!(
            holding("/disk/films/old/a"),
            Some(Path::new("/disk/films/old"))
        );
        assert_eq!(holding("/disk/films/new"), Some(Path::new("/disk/films")));
        assert_eq!(holding("/disk"), None);
        assert_eq!(holding("/disk/films 2"), None);
        assert_eq!(parts.inside(Path::new("/disk")).count(), 2);
        assert_eq!(parts.inside(Path::new("/disk/films")).count(), 1);
    }

    #[test]
    fn they_are_read_back_as_they_were_unless_damaged() {
        let parts = parts(&["/disk/films", "/disk/music"]);
        let bytes = parts.encode();
        assert_eq!(Parts::decode(&bytes), Some(parts));
        assert_eq!(Parts::decode(&bytes[..bytes.len() - 1]), None);
        assert_eq!(Parts::decode(b"something else"), None);
    }
}
