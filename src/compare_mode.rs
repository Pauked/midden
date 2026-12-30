//! Compares a scan in a file with another, or with a folder, with no window.

use std::fs::{self, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use crate::compare::report::{Report, printable};
use crate::compare::{Comparison, Side, folder_below};
use crate::date;
use crate::scan;
use crate::scan_file::{self, Record};
use crate::scan_mode::{self, PRIVATE, is_private};
use crate::tree::NodeId;

/// What to compare, and how much to say.
#[derive(Debug)]
pub struct Request {
    /// A scan of what there was.
    pub before: PathBuf,
    /// A scan, or a folder to scan now.
    pub after: PathBuf,
    /// The folder of the first to compare, if not all of it.
    pub before_folder: Option<PathBuf>,
    pub after_folder: Option<PathBuf>,
    pub every_file: bool,
    /// Where to put the list, if it isn't to be printed.
    pub to: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum Problem {
    #[error("{path} is a folder: the first has to be a scan of one", path = .0.display())]
    NotAScan(PathBuf),
    #[error("can't read {path}: {source}", path = path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Scan(#[from] scan_mode::Problem),
    #[error("there is no folder {folder} in {path}", folder = folder.display(), path = path.display())]
    NoFolder { folder: PathBuf, path: PathBuf },
    #[error("can't write {path}: {source}", path = path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("can't show the result: {0}")]
    Show(#[source] io::Error),
}

/// Prints what differs to `out`. `true` if nothing in the first is missing from
/// the second.
pub fn run(request: &Request, out: &mut impl Write) -> Result<bool, Problem> {
    if request.before.is_dir() {
        return Err(Problem::NotAScan(request.before.clone()));
    }
    // Found out now, and not at the end of a long scan.
    if let Some(to) = &request.to
        && fs::symlink_metadata(to).is_ok()
    {
        return Err(cannot_write(to, io::ErrorKind::AlreadyExists.into()));
    }
    let before = read(&request.before)?;
    let after = match request.after.is_dir() {
        true => scan_mode::record(&scan_mode::find(&request.after)?, scan::scan)?,
        false => read(&request.after)?,
    };
    let sides = (
        side(&before, request.before_folder.as_deref())?,
        side(&after, request.after_folder.as_deref())?,
    );
    let comparison = Comparison::between(sides.0, sides.1);
    let report = Report {
        before: sides.0,
        after: sides.1,
        comparison: &comparison,
        unnamed: before.unnamed,
        notes: notes(&before, &after),
    };
    match &request.to {
        Some(to) => {
            save(&report, request.every_file, to).map_err(|source| cannot_write(to, source))?;
            report.summary(out).map_err(Problem::Show)?;
            writeln!(out, "\nThe list is in {}", printable(to)).map_err(Problem::Show)?;
        }
        None => write(&report, request.every_file, out).map_err(Problem::Show)?,
    }
    tracing::info!(
        differences = comparison.differences.len(),
        same = comparison.same,
        "compared two scans"
    );
    Ok(comparison.is_all_there() && before.unnamed == 0)
}

fn read(file: &Path) -> Result<Record, Problem> {
    scan_file::read(file).map_err(|source| Problem::Read {
        path: file.to_owned(),
        source,
    })
}

fn side<'a>(record: &'a Record, folder: Option<&Path>) -> Result<Side<'a>, Problem> {
    let tree = &record.tree;
    let find = |folder: &Path| -> Result<NodeId, Problem> {
        let found = folder_below(tree, tree.root(), folder);
        found.ok_or_else(|| Problem::NoFolder {
            folder: folder.to_owned(),
            path: tree.path(tree.root()),
        })
    };
    Ok(Side {
        tree,
        folder: folder.map_or(Ok(tree.root()), find)?,
        unreadable: &record.unreadable,
    })
}

fn write(report: &Report<'_>, every_file: bool, out: &mut impl Write) -> io::Result<()> {
    report.summary(out)?;
    report.list(every_file, out)
}

/// Only the user can read it, as it is a list of their files.
fn save(report: &Report<'_>, every_file: bool, to: &Path) -> io::Result<()> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(PRIVATE)
        .open(to)?;
    let written = is_private(&file).and_then(|()| {
        let mut out = BufWriter::new(&file);
        write(report, every_file, &mut out)?;
        out.flush()
    });
    // Half a list could be taken for a whole one.
    written.inspect_err(|_| {
        if let Err(error) = fs::remove_file(to) {
            tracing::warn!("can't remove an unfinished list: {error}");
        }
    })
}

fn cannot_write(path: &Path, source: io::Error) -> Problem {
    Problem::Write {
        path: path.to_owned(),
        source,
    }
}

/// What each scan can't be relied on for.
fn notes(before: &Record, after: &Record) -> Vec<String> {
    let mut notes = Vec::new();
    for (record, which) in [(before, "first"), (after, "second")] {
        let when = date::format(record.time, std::time::SystemTime::now());
        notes.push(format!("The {which} is as it was on {when}."));
        if !record.tree.has_details() {
            notes.push(format!(
                "The {which} scan was saved by midden's window, so it has only the space each \
                 file took up, and one name for a file with several hard links."
            ));
        }
        if record.unnamed > 0 {
            notes.push(format!(
                "The {which} scan couldn't read {} items, and doesn't say which. What was in them \
                 is not in the comparison.",
                crate::size::count(record.unnamed as u64)
            ));
        }
        if record.is_limited {
            notes.push(format!(
                "The {which} scan was made without Full Disk Access, so files may be missing from it."
            ));
        }
    }
    notes
}
