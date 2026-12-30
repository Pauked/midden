//! A scan kept as a record, in a file the user named.
//!
//! Unlike the window's saved scans ([`cache`](crate::cache)) it is compressed,
//! and has what is needed to compare it with something else once the drive is
//! gone: see [`with_details`](Tree::with_details).
//!
//! It begins with the time and the folder, to tell whose it is without reading
//! it all. gzip has a checksum, so a damaged file is refused.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use flate2::Compression;
use flate2::bufread::GzDecoder;
use flate2::write::GzEncoder;

use crate::cache;
use crate::disk::Space;
use crate::tree::{FolderId, NodeId, Tree};

/// Change the number when the layout changes, and go on reading the old ones:
/// a record may be all there is of a drive.
pub const MAGIC: &[u8; 14] = b"midden scan 4\n";

const FOLDER: u8 = 0;
const FILE: u8 = 1;
/// Another name of a file that comes before it.
const OTHER_NAME: u8 = 2;
/// A folder that was not looked in.
const UNKNOWN_FOLDER: u8 = 3;

pub struct Record {
    pub tree: Tree,
    /// When the scan ended, to the second.
    pub time: SystemTime,
    /// As it was at the time, if it was a whole drive.
    pub space: Option<Space>,
    /// macOS was hiding some folders from midden.
    pub is_limited: bool,
    /// The files and folders that could not be read.
    pub unreadable: Vec<PathBuf>,
    /// How many more there were, in a scan from the window: it doesn't say which.
    pub unnamed: usize,
}

/// Writes a record, and returns what it was written to.
pub fn write<W: Write>(record: &Record, mut to: W) -> io::Result<W> {
    to.write_all(MAGIC)?;
    let gzip = GzEncoder::new(to, Compression::default());
    let mut out = BufWriter::new(gzip);
    let tree = &record.tree;
    let since_1970 = record.time.duration_since(SystemTime::UNIX_EPOCH);
    put(&mut out, since_1970.map_or(0, |time| time.as_secs()))?;
    put_text(&mut out, tree.name(tree.root()))?;
    // No drive has no size, so zeros mean it was not one.
    let space = record.space.unwrap_or(Space { total: 0, free: 0 });
    put(&mut out, space.total)?;
    put(&mut out, space.free)?;
    out.write_all(&[u8::from(record.is_limited)])?;
    put(&mut out, record.unreadable.len() as u64)?;
    for path in &record.unreadable {
        put_text(&mut out, path.as_os_str())?;
    }
    write_tree(tree, &mut out)?;
    out.into_inner().map_err(io::Error::from)?.finish()
}

/// Everything below the root, in the order it was found, so a folder comes
/// before what is in it.
fn write_tree(tree: &Tree, out: &mut impl Write) -> io::Result<()> {
    put(out, tree.nodes().skip(1).count() as u64)?;
    // Where each one goes in the file, as anything removed is left out.
    let mut places = vec![0_u32; tree.places()];
    for (place, id) in tree.nodes().enumerate().skip(1) {
        places[id.index()] = u32::try_from(place).map_err(io::Error::other)?;
        let parent = places[tree.parent(id).unwrap_or(tree.root()).index()];
        out.write_all(&[kind(tree, id)])?;
        out.write_all(&parent.to_le_bytes())?;
        if !tree.is_folder(id) {
            put(out, tree.size(id))?;
            put(out, tree.length(id).unwrap_or(0))?;
            put(out, tree.modified(id).unwrap_or(0))?;
        }
        put_text(out, tree.name(id))?;
    }
    Ok(())
}

fn kind(tree: &Tree, id: NodeId) -> u8 {
    match tree.is_folder(id) {
        true if tree.is_unknown_inside(id) => UNKNOWN_FOLDER,
        true => FOLDER,
        false if tree.is_counted_elsewhere(id) => OTHER_NAME,
        false => FILE,
    }
}

/// Reads a whole record, or a scan saved by the window. Fails if any of it is
/// missing or damaged.
pub fn read(file: &Path) -> io::Result<Record> {
    let mut start = Vec::new();
    let length = cache::MAGIC.len() as u64;
    File::open(file)?.take(length).read_to_end(&mut start)?;
    match start == *cache::MAGIC {
        true => read_saved(file),
        false => read_record(file),
    }
}

/// The window's scans don't say when they were made, but the file is dated then.
fn read_saved(file: &Path) -> io::Result<Record> {
    let time = fs::metadata(file)?.modified()?;
    let (tree, unnamed, space) = cache::decode(&fs::read(file)?).ok_or_else(damaged)?;
    Ok(Record {
        tree,
        time,
        space,
        is_limited: false,
        unreadable: Vec::new(),
        unnamed,
    })
}

fn read_record(file: &Path) -> io::Result<Record> {
    let mut from = open(file)?;
    let time = take_time(&mut from)?;
    let mut tree = Tree::new(take_text(&mut from)?).with_details();
    let space = Space {
        total: take(&mut from)?,
        free: take(&mut from)?,
    };
    let [is_limited] = take_bytes(&mut from)?;
    let count = take(&mut from)?;
    let unreadable = (0..count)
        .map(|_| take_text(&mut from).map(PathBuf::from))
        .collect::<io::Result<_>>()?;
    read_tree(&mut tree, &mut from)?;
    // Reading to the end is what checks the rest.
    if from.read(&mut [0])? != 0 || !from.into_inner().into_inner().fill_buf()?.is_empty() {
        return Err(damaged());
    }
    tree.sort();
    Ok(Record {
        tree,
        time,
        space: (space.total > 0).then_some(space),
        is_limited: is_limited != 0,
        unreadable,
        unnamed: 0,
    })
}

fn read_tree(tree: &mut Tree, from: &mut impl Read) -> io::Result<()> {
    // Where each folder went, by its place in the file.
    let mut folders: Vec<Option<FolderId>> = vec![Some(tree.top())];
    for _ in 0..take(from)? {
        let [kind] = take_bytes(from)?;
        let parent = usize::try_from(u32::from_le_bytes(take_bytes(from)?));
        let parent = parent.ok().and_then(|place| *folders.get(place)?);
        let parent = parent.filter(|_| tree.has_room()).ok_or_else(damaged)?;
        folders.push(match kind {
            FOLDER => Some(tree.add_folder(parent, take_text(from)?)),
            UNKNOWN_FOLDER => Some(tree.add_unknown_folder(parent, take_text(from)?)),
            FILE | OTHER_NAME => {
                let (size, length, modified) = (take(from)?, take(from)?, take(from)?);
                let name = take_text(from)?;
                let file = match kind {
                    FILE => tree.add_file(parent, name, size),
                    _ => tree.add_other_name(parent, name),
                };
                tree.set_length(file, length);
                tree.set_modified(file, modified);
                None
            }
            _ => return Err(damaged()),
        });
    }
    Ok(())
}

/// The folder a record is of, reading only its beginning.
pub fn root(file: &Path) -> io::Result<PathBuf> {
    let mut from = open(file)?;
    take_time(&mut from)?;
    take_text(&mut from).map(PathBuf::from)
}

type Contents = BufReader<GzDecoder<BufReader<File>>>;

fn open(file: &Path) -> io::Result<Contents> {
    let mut from = BufReader::new(File::open(file)?);
    if take_bytes(&mut from)? != *MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "it isn't a scan that this midden can read",
        ));
    }
    Ok(BufReader::new(GzDecoder::new(from)))
}

fn damaged() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "it is damaged")
}

fn put(out: &mut impl Write, number: u64) -> io::Result<()> {
    out.write_all(&number.to_le_bytes())
}

fn put_text(out: &mut impl Write, text: &OsStr) -> io::Result<()> {
    let length = u16::try_from(text.len()).map_err(io::Error::other)?;
    out.write_all(&length.to_le_bytes())?;
    out.write_all(text.as_bytes())
}

fn take(from: &mut impl Read) -> io::Result<u64> {
    take_bytes(from).map(u64::from_le_bytes)
}

fn take_bytes<const N: usize>(from: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn take_text(from: &mut impl Read) -> io::Result<OsString> {
    let mut text = vec![0; u16::from_le_bytes(take_bytes(from)?).into()];
    from.read_exact(&mut text)?;
    Ok(OsString::from_vec(text))
}

fn take_time(from: &mut impl Read) -> io::Result<SystemTime> {
    let time = SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(take(from)?));
    time.ok_or_else(damaged)
}
