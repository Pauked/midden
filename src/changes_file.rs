//! How changes are written in a file beside the scan they lead up to.

use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::cache::{checksum, take};
use crate::changes::{Changes, Item, Kind};

/// Change the number when the layout of the file changes.
const MAGIC: &[u8] = b"midden changes 1\n";

pub fn encode(changes: &Changes) -> io::Result<Vec<u8>> {
    let since = changes.since().duration_since(UNIX_EPOCH);
    let since = since.map_err(io::Error::other)?;
    let mut bytes = MAGIC.to_vec();
    bytes.extend(since.as_secs().to_le_bytes());
    bytes.extend(since.subsec_nanos().to_le_bytes());
    for item in changes.items() {
        let parent = u32::try_from(item.parent).map_err(io::Error::other)?;
        let length = u16::try_from(item.name.len()).map_err(io::Error::other)?;
        bytes.push(match item.kind {
            Kind::New => 0,
            Kind::Gone => 1,
            Kind::Changed => 2,
        });
        bytes.push(item.is_folder.into());
        bytes.extend(parent.to_le_bytes());
        bytes.extend(item.grown.to_le_bytes());
        bytes.extend(length.to_le_bytes());
        bytes.extend(item.name.as_bytes());
    }
    bytes.extend(checksum(&bytes).to_le_bytes());
    Ok(bytes)
}

/// `None` if it is damaged.
pub fn decode(bytes: &[u8]) -> Option<Changes> {
    let (contents, expected) = bytes.split_last_chunk::<8>()?;
    if checksum(contents) != u64::from_le_bytes(*expected) {
        return None;
    }
    let mut rest = contents.strip_prefix(MAGIC)?;
    let seconds = u64::from_le_bytes(take(&mut rest)?);
    let nanos = u32::from_le_bytes(take(&mut rest)?);
    let since: SystemTime = UNIX_EPOCH.checked_add(Duration::new(seconds, nanos))?;
    let mut items: Vec<Item> = Vec::new();
    while !rest.is_empty() {
        let [kind] = take(&mut rest)?;
        let [is_folder] = take(&mut rest)?;
        let parent = usize::try_from(u32::from_le_bytes(take(&mut rest)?)).ok()?;
        let grown = i64::from_le_bytes(take(&mut rest)?);
        let length = u16::from_le_bytes(take(&mut rest)?);
        let (name, after) = rest.split_at_checked(length.into())?;
        rest = after;
        let kind = match kind {
            0 => Kind::New,
            1 => Kind::Gone,
            2 => Kind::Changed,
            _ => return None,
        };
        // A folder comes before what is in it, and is added up from that.
        if parent > items.len().saturating_sub(1) {
            return None;
        }
        let is_folder = is_folder == 1;
        items.push(Item {
            name: OsStr::from_bytes(name).to_owned(),
            kind,
            is_folder,
            parent,
            grown,
        });
    }
    (!items.is_empty()).then(|| Changes::of(since, items))
}
