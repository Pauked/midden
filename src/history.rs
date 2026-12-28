//! What was searched for before, so it needn't be typed again.

use serde::{Deserialize, Serialize};

/// As many as fit in a menu.
const MOST: usize = 20;

/// The latest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct History(Vec<String>);

impl History {
    /// Puts it first, and only there. `unfinished` is what the same typing was
    /// remembered as a moment ago, which this replaces if it only goes on from it.
    pub fn add(&mut self, text: &str, unfinished: Option<&str>) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let is_more = |old: &str| text.starts_with(old) || old.starts_with(text);
        let unfinished = unfinished.filter(|old| is_more(old));
        self.0.retain(|old| {
            let is_same = old.to_lowercase() == text.to_lowercase();
            !is_same && Some(old.as_str()) != unfinished
        });
        self.0.insert(0, text.to_owned());
        self.0.truncate(MOST);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// The one before `text`, or the latest if `text` isn't one of them. `None`
    /// after the last.
    #[must_use]
    pub fn before(&self, text: &str) -> Option<&str> {
        let at = self.iter().position(|old| old == text.trim());
        self.0.get(at.map_or(0, |at| at + 1)).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::{History, MOST};

    fn after(searches: &[&str]) -> History {
        let mut history = History::default();
        for text in searches {
            history.add(text, None);
        }
        history
    }

    fn all(history: &History) -> Vec<&str> {
        history.iter().collect()
    }

    #[test]
    fn the_latest_is_first_and_nothing_is_there_twice() {
        let history = after(&["readme", ".mkv", " README ", "  "]);
        assert_eq!(all(&history), ["README", ".mkv"]);
    }

    #[test]
    fn typing_on_replaces_what_was_half_typed() {
        let mut history = after(&["graph", ".mkv", "gra"]);
        history.add("graph*.pas", Some("gra"));
        assert_eq!(all(&history), ["graph*.pas", ".mkv", "graph"]);
        history.add("readme", Some("graph*.pas"));
        assert_eq!(all(&history)[..2], ["readme", "graph*.pas"]);
    }

    #[test]
    fn the_oldest_are_forgotten() {
        let names: Vec<String> = (0..MOST + 5).map(|number| number.to_string()).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let history = after(&names);
        assert_eq!(all(&history).len(), MOST);
        assert_eq!(all(&history).last(), Some(&"5"));
    }

    #[test]
    fn goes_back_one_at_a_time() {
        let history = after(&["one", "two"]);
        assert_eq!(history.before(""), Some("two"));
        assert_eq!(history.before("two"), Some("one"));
        assert_eq!(history.before("one"), None);
    }
}
