//! How far a scan has got, and about how long is left.
//!
//! It goes by items and not bytes: a few big files can be most of a drive, and
//! the time goes on how many there are.

use std::time::{Duration, Instant};

use crate::size;
use crate::tree::Tree;

/// Before this, how fast it is going says little.
const TOO_SOON: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct Progress {
    started: Instant,
    /// About how many files and folders there are, if that is known.
    items: Option<u64>,
}

impl Progress {
    /// Of something that starts now.
    #[must_use]
    pub fn start(items: Option<u64>) -> Self {
        Self {
            started: Instant::now(),
            items,
        }
    }

    /// What to say about it, such as "Scanning: 3 files, 4.0 MB".
    #[must_use]
    pub fn describe(&self, doing: &str, tree: &Tree) -> String {
        let size = size::format(tree.size(tree.root()));
        let done = tree.places() as u64;
        let Some(items) = self.items_after(done) else {
            return format!("{doing}: {} files, {size}", size::count(tree.files()));
        };
        let left = left(done, items, self.started.elapsed());
        let left = left.map_or_else(String::new, |left| format!(", {left}"));
        let (done, items) = (size::count(done), about(items));
        format!("{doing}: {done} of about {items} items, {size}{left}")
    }

    /// How much is done, from 0 to 1, if there is a total to go by.
    #[must_use]
    pub fn share(&self, tree: &Tree) -> Option<f32> {
        let done = tree.places() as u64;
        let items = self.items_after(done).filter(|&items| items > 0)?;
        Some((done as f64 / items as f64) as f32)
    }

    /// The total. If more than that are done, it was no good.
    fn items_after(&self, done: u64) -> Option<u64> {
        self.items.filter(|&items| items >= done)
    }
}

/// If the rest goes as fast as what is done.
fn left(done: u64, items: u64, elapsed: Duration) -> Option<String> {
    if elapsed < TOO_SOON || done == 0 {
        return None;
    }
    let seconds = elapsed.as_secs_f64() * items.saturating_sub(done) as f64 / done as f64;
    Some(match (seconds / 60.0).round() as u64 {
        _ if seconds < 60.0 => "less than a minute left".to_owned(),
        1 => "about a minute left".to_owned(),
        minutes => format!("about {} minutes left", size::count(minutes)),
    })
}

/// A number to two figures or so: `13 million`, `3.7 million`, `460,000`.
fn about(number: u64) -> String {
    const MILLION: u64 = 1_000_000;
    if number >= 10 * MILLION {
        return format!("{} million", size::count((number + MILLION / 2) / MILLION));
    }
    if number >= MILLION {
        let tenths = (number + MILLION / 20) / (MILLION / 10);
        return format!("{}.{} million", tenths / 10, tenths % 10);
    }
    let unit = 10_u64.pow(number.max(1).ilog10().saturating_sub(1));
    size::count((number + unit / 2) / unit * unit)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Progress, about, left};
    use crate::tree::Tree;

    fn tree() -> Tree {
        let mut tree = Tree::new("/disk");
        let films = tree.add_folder(tree.top(), "films");
        tree.add_file(films, "long", 3_000_000);
        tree.add_file(films, "short", 1_000_000);
        tree
    }

    #[test]
    fn folders_count_as_items_as_they_do_in_the_total() {
        let said = Progress::start(Some(12_920_731)).describe("Scanning", &tree());
        assert_eq!(said, "Scanning: 4 of about 13 million items, 4.0 MB");
        assert_eq!(Progress::start(Some(16)).share(&tree()), Some(0.25));
    }

    #[test]
    fn without_a_total_that_can_be_right_it_counts_files() {
        for items in [None, Some(0), Some(3)] {
            let progress = Progress::start(items);
            let said = progress.describe("Scanning", &tree());
            assert_eq!(said, "Scanning: 2 files, 4.0 MB");
            assert_eq!(progress.share(&tree()), None);
        }
    }

    #[test]
    fn the_time_left_goes_by_how_fast_it_has_been() {
        let left = |done, seconds| left(done, 1_000, Duration::from_secs(seconds));
        assert_eq!(left(10, 4), None);
        assert_eq!(left(0, 60), None);
        assert_eq!(left(250, 100).as_deref(), Some("about 5 minutes left"));
        assert_eq!(left(500, 70).as_deref(), Some("about a minute left"));
        assert_eq!(left(500, 59).as_deref(), Some("less than a minute left"));
        assert_eq!(left(1_000, 600).as_deref(), Some("less than a minute left"));
    }

    #[test]
    fn totals_are_rounded() {
        for (number, text) in [
            (0, "0"),
            (7, "7"),
            (6_190, "6,200"),
            (458_732, "460,000"),
            (3_747_178, "3.7 million"),
            (9_960_000, "10.0 million"),
            (12_920_731, "13 million"),
        ] {
            assert_eq!(about(number), text);
        }
    }
}
