//! Words that differ from one Mac to another.

use std::sync::OnceLock;

static TRASH: OnceLock<&str> = OnceLock::new();

/// Settles what the Trash is called, once, before anything is drawn. Later calls
/// change nothing.
pub fn call_the_trash(name: &'static str) {
    TRASH.get_or_init(|| name);
}

/// What the Trash is called: Bin in British English. Unless told otherwise it is
/// Trash, so that tests and the demo are the same on every Mac.
#[must_use]
pub fn trash() -> &'static str {
    TRASH.get().copied().unwrap_or("Trash")
}

/// Text from a table, with this Mac's word for the Trash.
#[must_use]
pub fn localised(text: &str) -> String {
    text.replace("Trash", trash())
}
