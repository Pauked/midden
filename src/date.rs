//! Dates as people read them.

use std::time::{Duration, SystemTime};

use jiff::ZonedDateTime;

/// `27 December, 14:10`, with the year if it is not the same as `now`.
#[must_use]
pub fn format(time: SystemTime, now: SystemTime) -> String {
    let local = |time| ZonedDateTime::try_from(time).ok();
    // Only a damaged file could be dated beyond the year 9999.
    let (Some(time), Some(now)) = (local(time), local(now)) else {
        return "an unknown date".to_owned();
    };
    let format = if time.year() == now.year() {
        "%-d %B, %H:%M"
    } else {
        "%-d %B %Y, %H:%M"
    };
    time.strftime(format).to_string()
}

/// The same, for seconds since 1970.
#[must_use]
pub fn from_seconds(seconds: u64, now: SystemTime) -> String {
    let time = SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds));
    time.map_or_else(|| "an unknown date".to_owned(), |time| format(time, now))
}
