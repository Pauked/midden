//! Says what a comparison came to, as text.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::{Comparison, Difference, Side, Total, What, bytes, files, sum};
use crate::size;
use crate::tree::{NodeId, Tree};

pub struct Report<'a> {
    pub before: Side<'a>,
    pub after: Side<'a>,
    pub comparison: &'a Comparison,
    /// How many items the first scan couldn't read, and doesn't name.
    pub unnamed: usize,
    /// What to bear in mind about the scans.
    pub notes: Vec<String>,
}

/// Differences of one kind, and the side they are from.
struct Section<'a> {
    heading: &'static str,
    side: Side<'a>,
    found: Vec<&'a Difference>,
}

/// The differences of one kind in one folder.
#[derive(Default)]
struct Group<'a> {
    total: Total,
    found: Vec<&'a Difference>,
}

impl Report<'_> {
    /// What it all comes to.
    pub fn summary(&self, out: &mut impl Write) -> io::Result<()> {
        writeln!(out, "Compared {}", place(self.before))?;
        writeln!(out, "    with {}\n", place(self.after))?;
        for section in self.sections() {
            let total = sum(section.found.iter().copied());
            writeln!(out, "{}: {}", section.heading, describe(total))?;
        }
        if !self.comparison.unnamed.is_empty() {
            let count = size::number_of(self.comparison.unnamed.len() as u64, "item");
            writeln!(
                out,
                "Not in the first scan, as it couldn't read them: {count}"
            )?;
        }
        if self.comparison.is_all_there() {
            match self.unnamed as u64 {
                0 => writeln!(out, "Nothing is missing from the second")?,
                items => writeln!(
                    out,
                    "Nothing was found to be missing from the second, but the first scan couldn't read {}",
                    size::number_of(items, "item")
                )?,
            }
        }
        let same = size::number_of(self.comparison.same, "file");
        writeln!(out, "The same: {same}")?;
        for note in &self.notes {
            writeln!(out, "\nNote: {note}")?;
        }
        Ok(())
    }

    /// The folders with differences in them, largest first, and perhaps every
    /// file.
    pub fn list(&self, every_file: bool, out: &mut impl Write) -> io::Result<()> {
        for section in self.sections() {
            writeln!(out, "\n{}, by folder:", section.heading)?;
            for (path, group) in section.groups() {
                let whole = match group.found.as_slice() {
                    [one] if section.side.tree.is_folder(one.node) => whole(one),
                    _ => "",
                };
                let (size, files) = (size::format(group.total.bytes), group.total.files);
                let files = size::number_of(files, "file");
                writeln!(out, "{size:>10}  {files:>15}  {}{whole}", printable(&path))?;
                if every_file {
                    self.files(section.side, &path, &group, out)?;
                }
            }
        }
        if !self.comparison.unnamed.is_empty() {
            writeln!(out, "\nNot in the first scan, as it couldn't read them:")?;
            for path in &self.comparison.unnamed {
                writeln!(out, "    {}", printable(path))?;
            }
        }
        Ok(())
    }

    /// Those with anything in them.
    fn sections(&self) -> Vec<Section<'_>> {
        let differences = |heading, what| {
            let found = self.comparison.differences.iter();
            Section {
                heading,
                side: self.before,
                found: found.filter(|found| found.what == what).collect(),
            }
        };
        let extra = Section {
            heading: "Only in the second",
            side: self.after,
            found: self.comparison.extra.iter().collect(),
        };
        let mut sections = vec![
            differences("Only in the first", What::Missing),
            extra,
            differences("Different size", What::Different),
            differences("May differ", What::MayDiffer),
            differences("Can't tell", What::Unknown),
        ];
        sections.retain(|section| !section.found.is_empty());
        sections
    }

    fn files(
        &self,
        side: Side<'_>,
        folder: &Path,
        group: &Group<'_>,
        out: &mut impl Write,
    ) -> io::Result<()> {
        let tree = side.tree;
        for found in &group.found {
            if tree.is_folder(found.node) && found.other.is_some() {
                continue;
            }
            let mut paths: Vec<(PathBuf, NodeId)> = files(tree, found.node)
                .into_iter()
                .map(|file| (below(side, file), file))
                .collect();
            paths.sort();
            for (path, file) in paths {
                let was = size::exact(bytes(tree, file));
                let is = found.other.map(|other| bytes(self.after.tree, other));
                let is = is.map_or_else(String::new, |is| format!(", now {}", size::exact(is)));
                let name = printable(path.strip_prefix(folder).unwrap_or(&path));
                writeln!(out, "{:29}  {name}  ({was}{is})", "")?;
            }
        }
        Ok(())
    }
}

impl<'a> Section<'a> {
    /// By folder, largest first.
    fn groups(&self) -> Vec<(PathBuf, Group<'a>)> {
        let tree = self.side.tree;
        let mut groups: BTreeMap<PathBuf, Group<'a>> = BTreeMap::new();
        for &found in &self.found {
            // A whole folder is a group of its own.
            let folder = match tree.is_folder(found.node) {
                true => found.node,
                false => tree.parent(found.node).unwrap_or(found.node),
            };
            let group = groups.entry(below(self.side, folder)).or_default();
            group.total.files += found.total.files;
            group.total.bytes += found.total.bytes;
            group.found.push(found);
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        // Those of one size stay in the order of their paths.
        groups.sort_by_key(|(_, group)| Reverse(group.total.bytes));
        groups
    }
}

fn whole(found: &Difference) -> &'static str {
    match found.other {
        Some(_) => "  (couldn't be read)",
        None => "  (the whole folder)",
    }
}

fn describe(total: Total) -> String {
    let files = size::number_of(total.files, "file");
    format!("{files}, {}", size::format(total.bytes))
}

/// The folder compared, in full.
fn place(side: Side<'_>) -> String {
    printable(&side.tree.path(side.folder))
}

/// Where something is, below the folder compared.
fn below(side: Side<'_>, node: NodeId) -> PathBuf {
    let up = |node: &NodeId| Tree::parent(side.tree, *node);
    let mut names: Vec<_> = std::iter::successors(Some(node), up)
        .take_while(|&node| node != side.folder)
        .map(|node| side.tree.name(node))
        .collect();
    if names.is_empty() {
        return PathBuf::from(".");
    }
    names.reverse();
    names.iter().collect()
}

/// On one line, whatever is in the name.
#[must_use]
pub fn printable(path: &Path) -> String {
    let text = path.display().to_string();
    if !text.contains(char::is_control) {
        return text;
    }
    let escape = |letter: char| match letter.is_control() {
        true => letter.escape_default().to_string(),
        false => letter.to_string(),
    };
    text.chars().map(escape).collect()
}
