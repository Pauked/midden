//! A record on its way to being a file. It is written beside the last one, and
//! takes its place only when it is whole.

use std::fs::{self, File, OpenOptions, Permissions, TryLockError};
use std::io::{self, BufWriter, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::Problem;
use crate::scan_file::{self, MAGIC};

/// Only the user can read or write it.
pub(crate) const PRIVATE: u32 = 0o600;

/// Removed when dropped, unless it was finished. Locked until then, so that two
/// scans can't write it at once.
pub struct Unfinished {
    /// Where it will go.
    file: PathBuf,
    path: PathBuf,
    writer: File,
}

impl Unfinished {
    /// Fails if `file` is there and is anything but a record of `root`. The
    /// folder it is in has to be there: one that isn't may be on a drive that is
    /// not connected.
    pub fn start(file: &Path, root: &Path) -> Result<Self, Problem> {
        let file = resolve(file).map_err(|source| cannot_write(file, source))?;
        check_replaceable(&file, root)?;
        let mut path = file.clone().into_os_string();
        path.push(".new");
        let path = PathBuf::from(path);
        let writer = open(&path).map_err(|source| cannot_write(&path, source))?;
        Ok(Self { file, path, writer })
    }

    pub fn finish(
        self,
        write: impl FnOnce(BufWriter<&File>) -> io::Result<BufWriter<&File>>,
    ) -> Result<(), Problem> {
        let finish = || {
            write(BufWriter::new(&self.writer))?.into_inner()?;
            self.writer.sync_all()?;
            fs::rename(&self.path, &self.file)
        };
        finish().map_err(|source| cannot_write(&self.file, source))
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        // Once finished, there is nothing of that name.
        if is_at(&self.writer, &self.path)
            && let Err(error) = fs::remove_file(&self.path)
        {
            tracing::warn!("can't remove an unfinished scan: {error}");
        }
    }
}

fn cannot_write(path: &Path, source: io::Error) -> Problem {
    Problem::Write {
        path: path.to_owned(),
        source,
    }
}

/// Where a file is, or will be, if it is reached by a link.
fn resolve(file: &Path) -> io::Result<PathBuf> {
    if fs::symlink_metadata(file).is_ok() {
        return file.canonicalize();
    }
    let name = file.file_name().ok_or(io::ErrorKind::InvalidFilename)?;
    let folder = match file.parent() {
        Some(folder) if folder != Path::new("") => folder,
        _ => Path::new("."),
    };
    Ok(folder.canonicalize()?.join(name))
}

fn check_replaceable(file: &Path, root: &Path) -> Result<(), Problem> {
    match scan_file::root(file) {
        Ok(other) if other == root => Ok(()),
        Ok(other) => Err(Problem::AnotherFolder {
            path: file.to_owned(),
            root: other,
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(Problem::NotAScan {
            path: file.to_owned(),
            source,
        }),
    }
}

/// Opens an empty file that nobody else can read. One may be left from a scan
/// that was killed.
fn open(path: &Path) -> io::Result<File> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(PRIVATE)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Err(in_use()),
        Err(TryLockError::Error(error)) => return Err(error),
    }
    // Between opening and locking it, another scan may have finished with it. It
    // would then be a good record by now.
    if !is_at(&file, path) {
        return Err(in_use());
    }
    let mut start = Vec::new();
    let length = MAGIC.len() as u64;
    Read::by_ref(&mut file)
        .take(length)
        .read_to_end(&mut start)?;
    if !MAGIC.starts_with(&start) {
        return Err(io::Error::other("there is something else of that name"));
    }
    file.set_permissions(Permissions::from_mode(PRIVATE))?;
    is_private(&file)?;
    file.set_len(0)?;
    io::Seek::rewind(&mut file)?;
    Ok(file)
}

/// Some drives, such as those made for Windows, take no notice of who may read
/// a file.
pub(crate) fn is_private(file: &File) -> io::Result<()> {
    match file.metadata()?.mode() & 0o077 {
        0 => Ok(()),
        _ => Err(io::Error::other(
            "others could read it there, and it has the names of your files",
        )),
    }
}

fn in_use() -> io::Error {
    io::Error::other("another scan is writing it")
}

fn is_at(file: &File, path: &Path) -> bool {
    match (file.metadata(), fs::symlink_metadata(path)) {
        (Ok(file), Ok(found)) => (file.dev(), file.ino()) == (found.dev(), found.ino()),
        _ => false,
    }
}
