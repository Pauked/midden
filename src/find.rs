//! Finds files and folders by name, and how much of every folder they take up.
//!
//! One look through a scan answers for every folder in it, so that going from
//! one to another needs no second look.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ffi::OsStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use crate::system;
use crate::tree::{NodeId, Tree};

const THREADS: usize = 8;
/// How many names a thread looks through before asking for more.
const AT_A_TIME: usize = 1 << 15;

/// What was typed. A name must have every word in it, one of the endings, like
/// `.mkv`, if there are any, and one of the shapes, like `film*.mkv`, if there
/// are any of those.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    words: Vec<Spellings>,
    endings: Vec<Spellings>,
    /// The whole of a name, where `*` is anything and `?` is one character.
    shapes: Vec<Spellings>,
}

/// One word in lower case, in each way that a disk may hold it.
type Spellings = Vec<String>;

impl Pattern {
    /// `None` if there is nothing to look for yet.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let mut pattern = Self {
            words: Vec::new(),
            endings: Vec::new(),
            shapes: Vec::new(),
        };
        for term in terms(text) {
            let term = term.to_lowercase();
            if term.chars().all(|c| matches!(c, '*' | '.')) {
                continue;
            }
            // `*.mkv` is the same as `.mkv`.
            let plain = term.strip_prefix('*').filter(|rest| rest.starts_with('.'));
            let plain = plain.unwrap_or(&term);
            let (term, kind) = if plain.contains(['*', '?']) {
                (term.as_str(), &mut pattern.shapes)
            } else if plain.starts_with('.') {
                (plain, &mut pattern.endings)
            } else {
                (plain, &mut pattern.words)
            };
            kind.push(system::spellings(term));
        }
        let kinds = [&pattern.words, &pattern.endings, &pattern.shapes];
        let is_empty = kinds.iter().all(|kind| kind.is_empty());
        (!is_empty).then_some(pattern)
    }

    #[must_use]
    pub fn matches(&self, name: &OsStr) -> bool {
        let name = name.as_encoded_bytes();
        let is = |term: &Spellings, fits: fn(&[u8], &str) -> bool| {
            term.iter().any(|spelling| fits(name, spelling))
        };
        let is_any =
            |terms: &[Spellings], fits| terms.is_empty() || terms.iter().any(|term| is(term, fits));
        is_any(&self.endings, ends_with)
            && is_any(&self.shapes, has_shape)
            && self.words.iter().all(|word| is(word, contains))
    }
}

/// What is between spaces, or between quotes. A quote still to be closed goes to
/// the end.
fn terms(text: &str) -> impl Iterator<Item = &str> {
    let parts = text.split(['"', '“', '”']).enumerate();
    parts.flat_map(|(index, part)| {
        let is_quoted = index % 2 == 1;
        let quoted = is_quoted.then_some(part).filter(|part| !part.is_empty());
        let words = (!is_quoted).then(|| part.split_whitespace());
        quoted.into_iter().chain(words.into_iter().flatten())
    })
}

fn has_shape(name: &[u8], shape: &str) -> bool {
    if shape.is_ascii() {
        return fits(name, shape.as_bytes());
    }
    in_lower_case(name).is_some_and(|name| fits(name.as_bytes(), shape.as_bytes()))
}

/// Tries each `*` as nothing, then as one more byte whenever what follows it
/// doesn't fit. Only the last one needs going back to.
fn fits(name: &[u8], shape: &[u8]) -> bool {
    let (mut at, mut in_shape) = (0, 0);
    let mut last_star: Option<(usize, usize)> = None;
    while at < name.len() {
        match shape.get(in_shape) {
            Some(b'*') => {
                in_shape += 1;
                last_star = Some((at, in_shape));
            }
            Some(b'?') => {
                at += 1;
                // A character can be several bytes.
                while name.get(at).is_some_and(|byte| byte & 0xC0 == 0x80) {
                    at += 1;
                }
                in_shape += 1;
            }
            Some(byte) if byte.eq_ignore_ascii_case(&name[at]) => {
                at += 1;
                in_shape += 1;
            }
            _ => {
                let Some((start, after)) = last_star else {
                    return false;
                };
                (at, in_shape) = (start + 1, after);
                last_star = Some((at, after));
            }
        }
    }
    shape[in_shape..].iter().all(|&byte| byte == b'*')
}

fn contains(name: &[u8], word: &str) -> bool {
    if !word.is_ascii() {
        return in_lower_case(name).is_some_and(|name| name.contains(word));
    }
    let word = word.as_bytes();
    let Some(&first) = word.first() else {
        return true;
    };
    let starts = name.windows(word.len());
    let mut starts = starts.filter(|start| start[0].to_ascii_lowercase() == first);
    starts.any(|start| start.eq_ignore_ascii_case(word))
}

fn ends_with(name: &[u8], ending: &str) -> bool {
    if !ending.is_ascii() {
        return in_lower_case(name).is_some_and(|name| name.ends_with(ending));
    }
    let start = name.len().checked_sub(ending.len());
    start.is_some_and(|start| name[start..].eq_ignore_ascii_case(ending.as_bytes()))
}

/// For what only has upper and lower case beyond the plain alphabet. `None` if
/// the name is in the plain alphabet, so can't match it.
fn in_lower_case(name: &[u8]) -> Option<String> {
    (!name.is_ascii()).then(|| String::from_utf8_lossy(name).to_lowercase())
}

/// Its own name matches.
const MATCHES: u8 = 1;
/// It is in a folder whose name does.
const INSIDE: u8 = 2;

/// Everything in a scan that matches.
#[derive(Debug)]
pub struct Found {
    /// By [`NodeId::index`], as are the rest.
    marks: Vec<u8>,
    /// How many are in a folder, at any depth.
    counts: Vec<u32>,
    /// The bytes they take up in a folder that isn't found itself. Something in
    /// a folder that is found counts once.
    sizes: Vec<u64>,
}

impl Found {
    /// `None` if it was told to stop.
    #[must_use]
    pub fn look(tree: &Tree, pattern: &Pattern, stop: &AtomicBool) -> Option<Self> {
        let mut found = Self {
            marks: mark(tree, pattern, stop)?,
            counts: vec![0; tree.places()],
            sizes: vec![0; tree.places()],
        };
        found.mark_inside(tree);
        found.add_up(tree);
        (!stop.load(Ordering::Relaxed)).then_some(found)
    }

    fn mark_inside(&mut self, tree: &Tree) {
        for index in 0..self.marks.len() {
            // One inside another has been done with that.
            if self.marks[index] != MATCHES {
                continue;
            }
            let mut inside = tree.children(tree.at(index)).to_vec();
            while let Some(node) = inside.pop() {
                self.marks[node.index()] |= INSIDE;
                inside.extend_from_slice(tree.children(node));
            }
        }
    }

    /// From the last to the first, as a folder comes before what is in it.
    fn add_up(&mut self, tree: &Tree) {
        for index in (0..self.marks.len()).rev() {
            let mark = self.marks[index];
            let count = self.counts[index] + u32::from(mark & MATCHES);
            if count == 0 {
                continue;
            }
            let node = tree.at(index);
            if let Some(parent) = tree.parent(node) {
                self.counts[parent.index()] += count;
                if mark & INSIDE == 0 {
                    self.sizes[parent.index()] += self.size(tree, node);
                }
            }
        }
    }

    fn mark(&self, node: NodeId) -> u8 {
        // Anything newer than this wasn't looked at.
        self.marks.get(node.index()).copied().unwrap_or(0)
    }

    /// Whether it matches, or is in a folder that does.
    #[must_use]
    pub fn has(&self, node: NodeId) -> bool {
        self.mark(node) != 0
    }

    /// How many things below a folder match.
    #[must_use]
    pub fn count_in(&self, folder: NodeId) -> u32 {
        self.counts.get(folder.index()).copied().unwrap_or(0)
    }

    /// How much of a file or folder was found: all of it, if it was itself.
    #[must_use]
    pub fn size(&self, tree: &Tree, node: NodeId) -> u64 {
        match self.has(node) {
            true => tree.size(node),
            false => self.sizes.get(node.index()).copied().unwrap_or(0),
        }
    }

    /// The largest `count` things below a folder that match, largest first. A
    /// folder is no smaller than what is in it, so few need looking into.
    #[must_use]
    pub fn largest(&self, tree: &Tree, folder: NodeId, count: usize) -> Vec<NodeId> {
        let entry = |node: NodeId| {
            let name = Reverse(tree.name(node));
            let size = self.size(tree, node);
            (size, tree.is_folder(node), name, Reverse(node))
        };
        let inside = |folder: NodeId| {
            let children = tree.children(folder).iter().copied();
            children.filter(|&node| self.mark(node) & MATCHES != 0 || self.count_in(node) > 0)
        };
        let mut largest: BinaryHeap<_> = inside(folder).map(entry).collect();
        let mut found = Vec::new();
        while found.len() < count
            && let Some((.., Reverse(node))) = largest.pop()
        {
            if self.mark(node) & MATCHES != 0 {
                found.push(node);
            }
            largest.extend(inside(node).map(entry));
        }
        found
    }

    /// The largest file that was found in something, going down through whatever
    /// has the most of it.
    #[must_use]
    pub fn largest_file(&self, tree: &Tree, node: NodeId) -> NodeId {
        let next = |&node: &NodeId| {
            let children = tree.children(node).iter().copied();
            children.max_by_key(|&child| self.size(tree, child))
        };
        std::iter::successors(Some(node), next)
            .last()
            .unwrap_or(node)
    }
}

/// Looks at every name, on several threads. `None` if told to stop.
fn mark(tree: &Tree, pattern: &Pattern, stop: &AtomicBool) -> Option<Vec<u8>> {
    let mut marks = vec![0; tree.places()];
    let threads = marks.len().div_ceil(AT_A_TIME).min(THREADS);
    let parts = Mutex::new(marks.chunks_mut(AT_A_TIME).enumerate());
    let next = || parts.lock().unwrap_or_else(PoisonError::into_inner).next();
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while !stop.load(Ordering::Relaxed)
                    && let Some((part, marks)) = next()
                {
                    let start = part * AT_A_TIME;
                    for (index, mark) in marks.iter_mut().enumerate() {
                        let node = tree.at(start + index);
                        // The root is named by its path, and is never below
                        // anything that could show it.
                        let is_there = tree.parent(node).is_some() && !tree.is_gone(node);
                        if is_there && pattern.matches(tree.name(node)) {
                            *mark = MATCHES;
                        }
                    }
                }
            });
        }
    });
    (!stop.load(Ordering::Relaxed)).then_some(marks)
}
