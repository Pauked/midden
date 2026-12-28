//! Lists a folder with macOS's `getattrlistbulk`, which returns names and sizes
//! for many files in one call. The standard library needs a call for each file.

use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

/// Room for about a thousand files in each call.
const BUFFER_SIZE: usize = 128 * 1024;
/// How much of a very full folder to read before handing that over. Most folders
/// are far smaller, and are handed over once.
pub const PART: usize = 10_000;
/// Missing from `libc`; from `<sys/attr.h>`.
const ATTR_CMN_ERROR: u32 = 0x2000_0000;
/// `VDIR` from `<sys/vnode.h>`.
const TYPE_FOLDER: u32 = 2;
/// Missing from `libc`; from `<sys/stat.h>`. Only in the cloud: a folder that
/// has not been fetched, or a file that has not been downloaded.
const SF_DATALESS: u32 = 0x4000_0000;

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub name: OsString,
    pub kind: Kind,
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Folder,
    /// A folder whose contents are only in the cloud, so nothing in it is on
    /// this disk. Opening it would have them fetched, which is slow.
    CloudFolder,
    /// Anything else, including a symbolic link itself.
    File {
        /// Bytes used on disk.
        size: u64,
        links: u32,
        id: u64,
        /// When it was last changed, in seconds since 1970.
        modified: u64,
    },
    Unreadable,
}

/// The end of a folder.
#[derive(Debug)]
pub struct Listing {
    /// All of them, or those since the last part.
    pub entries: Vec<Entry>,
    /// The listing stopped early, so some entries are missing.
    pub is_partial: bool,
}

/// An open folder.
pub struct Folder(File);

impl Folder {
    pub fn open(path: &Path) -> io::Result<Self> {
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(path)
            .map(Self)
    }

    /// The number of the volume it is on.
    pub fn volume(&self) -> io::Result<u64> {
        Ok(self.0.metadata()?.dev())
    }

    /// `buffer` is kept by the caller so it can be used again. A very full folder
    /// is given to `hand_over` in parts as it is read, and the rest returned.
    pub fn list(&self, buffer: &mut Buffer, mut hand_over: impl FnMut(Vec<Entry>)) -> Listing {
        let mut entries = Vec::new();
        loop {
            match self.next_batch(buffer) {
                Ok(0) => {
                    return Listing {
                        entries,
                        is_partial: false,
                    };
                }
                Ok(count) => {
                    let before = entries.len();
                    entries.extend(Records(&buffer.0).take(count).map_while(parse));
                    if entries.len() - before == count {
                        if entries.len() >= PART {
                            hand_over(std::mem::take(&mut entries));
                        }
                        continue;
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => {}
            }
            return Listing {
                entries,
                is_partial: true,
            };
        }
    }

    /// Fills the buffer and says how many records are in it; none at the end.
    fn next_batch(&self, buffer: &mut Buffer) -> io::Result<usize> {
        let mut wanted = libc::attrlist {
            bitmapcount: libc::ATTR_BIT_MAP_COUNT,
            reserved: 0,
            commonattr: libc::ATTR_CMN_RETURNED_ATTRS
                | ATTR_CMN_ERROR
                | libc::ATTR_CMN_NAME
                | libc::ATTR_CMN_OBJTYPE
                | libc::ATTR_CMN_MODTIME
                | libc::ATTR_CMN_FLAGS
                | libc::ATTR_CMN_FILEID,
            volattr: 0,
            dirattr: 0,
            fileattr: libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE,
            forkattr: 0,
        };
        // SAFETY: the file is open for as long as `self`, `wanted` is a valid
        // attribute list, and the buffer is writable for the length given.
        let count = unsafe {
            libc::getattrlistbulk(
                self.0.as_raw_fd(),
                (&raw mut wanted).cast(),
                buffer.0.as_mut_ptr().cast(),
                buffer.0.len(),
                0,
            )
        };
        usize::try_from(count).map_err(|_| io::Error::last_os_error())
    }
}

pub struct Buffer(Vec<u8>);

impl Default for Buffer {
    fn default() -> Self {
        Self(vec![0; BUFFER_SIZE])
    }
}

/// Splits a buffer into records, each starting with its own length.
struct Records<'a>(&'a [u8]);

impl<'a> Iterator for Records<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        let length = usize::try_from(Fields(self.0).u32()?).ok()?;
        let (record, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        record.get(size_of::<u32>()..)
    }
}

/// Reads one record. A field is only there if the record says so, and they
/// come in the order the manual page gives.
fn parse(record: &[u8]) -> Option<Entry> {
    let mut fields = Fields(record);
    let common = fields.u32()?;
    let _volume = fields.u32()?;
    let _folder = fields.u32()?;
    let file = fields.u32()?;
    let _fork = fields.u32()?;

    let has_error = common & ATTR_CMN_ERROR != 0 && fields.u32()? != 0;
    let name = if common & libc::ATTR_CMN_NAME != 0 {
        fields.name()?
    } else {
        OsString::new()
    };
    if has_error || common & libc::ATTR_CMN_OBJTYPE == 0 {
        return Some(Entry {
            name,
            kind: Kind::Unreadable,
        });
    }
    let is_folder = fields.u32()? == TYPE_FOLDER;
    let modified = if common & libc::ATTR_CMN_MODTIME != 0 {
        let seconds = fields.u64()?;
        let _nanoseconds = fields.u64()?;
        // Before 1970 it is negative, which a disk only says by mistake.
        i64::try_from(seconds).map_or(0, i64::unsigned_abs)
    } else {
        0
    };
    let flags = if common & libc::ATTR_CMN_FLAGS != 0 {
        fields.u32()?
    } else {
        0
    };
    if is_folder {
        let kind = match flags & SF_DATALESS {
            0 => Kind::Folder,
            _ => Kind::CloudFolder,
        };
        return Some(Entry { name, kind });
    }
    let id = if common & libc::ATTR_CMN_FILEID != 0 {
        fields.u64()?
    } else {
        0
    };
    let links = if file & libc::ATTR_FILE_LINKCOUNT != 0 {
        fields.u32()?
    } else {
        1
    };
    let size = if file & libc::ATTR_FILE_ALLOCSIZE != 0 {
        fields.u64()?
    } else {
        0
    };
    Some(Entry {
        name,
        kind: Kind::File {
            size,
            links,
            id,
            modified,
        },
    })
}

struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn u32(&mut self) -> Option<u32> {
        let (bytes, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u32::from_ne_bytes(*bytes))
    }

    fn u64(&mut self) -> Option<u64> {
        let (bytes, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u64::from_ne_bytes(*bytes))
    }

    /// A name is kept at the end of the record; the field says how far on from
    /// itself, and how long it is with its closing zero.
    fn name(&mut self) -> Option<OsString> {
        let field = self.0;
        let offset = usize::try_from(self.u32()?).ok()?;
        let length = usize::try_from(self.u32()?).ok()?;
        let bytes = field.get(offset..offset.checked_add(length)?)?;
        let name = bytes.strip_suffix(&[0]).unwrap_or(bytes);
        Some(OsStr::from_bytes(name).to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::{Entry, Kind, Records, SF_DATALESS, TYPE_FOLDER, parse};

    const TYPE_FILE: u32 = 1;

    /// A record as `getattrlistbulk` writes it, without its length: every
    /// attribute midden asks for, in their order, then the name.
    fn record(kind: u32, flags: u32) -> Vec<u8> {
        let common = libc::ATTR_CMN_RETURNED_ATTRS
            | libc::ATTR_CMN_NAME
            | libc::ATTR_CMN_OBJTYPE
            | libc::ATTR_CMN_MODTIME
            | libc::ATTR_CMN_FLAGS
            | libc::ATTR_CMN_FILEID;
        let file = libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE;
        let name = b"thing\0";
        let mut fields: Vec<u8> = [common, 0, 0, file, 0]
            .iter()
            .flat_map(|field| field.to_ne_bytes())
            .collect();
        let name_field = fields.len();
        fields.extend([0; 8]);
        fields.extend(kind.to_ne_bytes());
        fields.extend(1_700_000_000_u64.to_ne_bytes());
        fields.extend(0_u64.to_ne_bytes());
        fields.extend(flags.to_ne_bytes());
        fields.extend(42_u64.to_ne_bytes());
        if kind == TYPE_FILE {
            fields.extend(1_u32.to_ne_bytes());
            fields.extend(4096_u64.to_ne_bytes());
        }
        let offset = u32::try_from(fields.len() - name_field).unwrap_or(0);
        fields[name_field..name_field + 4].copy_from_slice(&offset.to_ne_bytes());
        fields[name_field + 4..name_field + 8].copy_from_slice(&6_u32.to_ne_bytes());
        fields.extend(name);
        fields
    }

    fn kind(record: &[u8]) -> Option<Kind> {
        parse(record).map(|entry: Entry| entry.kind)
    }

    #[test]
    fn a_damaged_record_is_refused_not_misread() {
        // Claims to be longer than the buffer, then too short for its fields.
        assert!(Records(&[200, 0, 0, 0, 1, 2]).next().is_none());
        assert!(parse(&[0; 12]).is_none());
    }

    #[test]
    fn a_folder_only_in_the_cloud_is_told_apart() {
        assert_eq!(
            kind(&record(TYPE_FOLDER, SF_DATALESS)),
            Some(Kind::CloudFolder)
        );
        assert_eq!(kind(&record(TYPE_FOLDER, 0)), Some(Kind::Folder));
    }

    #[test]
    fn a_file_is_read_past_its_flags() {
        let file = Some(Kind::File {
            size: 4096,
            links: 1,
            id: 42,
            modified: 1_700_000_000,
        });
        assert_eq!(kind(&record(TYPE_FILE, SF_DATALESS)), file);
        assert_eq!(kind(&record(TYPE_FILE, 0)), file);
    }
}
