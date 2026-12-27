//! Reads the sizes of everything in a folder. Never writes anything.

use std::collections::HashSet;
use std::fs::{self, DirEntry, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::tree::{FolderId, Tree, TreeBuilder};

/// What a scan has found so far, for showing while it runs.
#[derive(Debug, Default)]
pub struct Progress {
    files: AtomicU64,
    bytes: AtomicU64,
}

impl Progress {
    #[must_use]
    pub fn files(&self) -> u64 {
        self.files.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }
}

#[derive(Debug)]
pub struct Scan {
    pub tree: Tree,
    pub files: u64,
    /// Files and folders that could not be read, so are missing from the sizes.
    pub unreadable: Vec<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
#[error("can't read {path}: {source}")]
pub struct ScanError {
    path: PathBuf,
    source: io::Error,
}

/// Scans `root` and everything below it on the same volume. Sizes are the space
/// used on disk; symbolic links are not followed, and a file with several hard
/// links is counted once.
pub fn scan(root: &Path, progress: &Progress) -> Result<Scan, ScanError> {
    let error = |source| ScanError {
        path: root.to_owned(),
        source,
    };
    let volume = fs::metadata(root).map_err(error)?.dev();
    fs::read_dir(root).map_err(error)?;

    let mut scanner = Scanner {
        builder: TreeBuilder::new(root),
        volume,
        progress,
        linked: HashSet::new(),
        waiting: Vec::new(),
        unreadable: Vec::new(),
    };
    let top = scanner.builder.root();
    scanner.waiting.push((root.to_owned(), top));
    while let Some((path, folder)) = scanner.waiting.pop() {
        scanner.read_folder(&path, folder);
    }
    Ok(Scan {
        tree: scanner.builder.finish(),
        files: progress.files(),
        unreadable: scanner.unreadable,
    })
}

struct Scanner<'a> {
    builder: TreeBuilder,
    volume: u64,
    progress: &'a Progress,
    /// Files with more than one hard link that have been counted.
    linked: HashSet<u64>,
    waiting: Vec<(PathBuf, FolderId)>,
    unreadable: Vec<PathBuf>,
}

impl Scanner<'_> {
    fn read_folder(&mut self, path: &Path, folder: FolderId) {
        let Ok(entries) = fs::read_dir(path) else {
            self.unreadable.push(path.to_owned());
            return;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                self.unreadable.push(path.to_owned());
                return;
            };
            // Describes a symbolic link itself, not what it points to.
            match entry.metadata() {
                Ok(metadata) => self.add(&entry, &metadata, folder),
                Err(_) => self.unreadable.push(entry.path()),
            }
        }
    }

    fn add(&mut self, entry: &DirEntry, metadata: &Metadata, parent: FolderId) {
        if metadata.is_dir() {
            if metadata.dev() == self.volume {
                let folder = self.builder.add_folder(parent, entry.file_name());
                self.waiting.push((entry.path(), folder));
            }
            return;
        }
        if metadata.nlink() > 1 && !self.linked.insert(metadata.ino()) {
            return;
        }
        // Always counted in 512-byte blocks, whatever the disk uses.
        let size = metadata.blocks() * 512;
        self.builder.add_file(parent, entry.file_name(), size);
        self.progress.files.fetch_add(1, Ordering::Relaxed);
        self.progress.bytes.fetch_add(size, Ordering::Relaxed);
    }
}
