//! What this Mac calls things, going by the languages in its settings.

use objc2_foundation::{NSArray, NSBundle, NSLocale, NSString};

/// The kinds of English macOS has its own words in. Plain `en` is American.
const ENGLISH: [&str; 3] = ["en", "en-GB", "en-AU"];

/// What the Finder calls the Trash, or would in English.
#[must_use]
pub fn trash() -> &'static str {
    trash_in(&NSLocale::preferredLanguages())
}

/// macOS does the matching, as Ireland and India go with Britain but Canada
/// does not.
fn trash_in(languages: &NSArray<NSString>) -> &'static str {
    let known = NSArray::from_retained_slice(&ENGLISH.map(NSString::from_str));
    let best = NSBundle::preferredLocalizationsFromArray_forPreferences(&known, Some(languages));
    match best.firstObject() {
        Some(english) if english.to_string() != "en" => "Bin",
        _ => "Trash",
    }
}

/// The ways a disk may hold a word. An accent can be part of its letter or a
/// character of its own, which look the same; macOS has written names both ways.
#[must_use]
pub fn spellings(word: &str) -> Vec<String> {
    if word.is_ascii() {
        return vec![word.to_owned()];
    }
    let text = NSString::from_str(word);
    let whole = text.precomposedStringWithCanonicalMapping().to_string();
    let apart = text.decomposedStringWithCanonicalMapping().to_string();
    if whole == apart {
        vec![whole]
    } else {
        vec![whole, apart]
    }
}

#[cfg(test)]
mod tests {
    use super::trash_in;
    use objc2_foundation::{NSArray, NSString};

    fn word(languages: &[&str]) -> &'static str {
        let languages: Vec<_> = languages.iter().map(|l| NSString::from_str(l)).collect();
        trash_in(&NSArray::from_retained_slice(&languages))
    }

    #[test]
    fn it_is_the_bin_wherever_the_finder_says_so() {
        for language in ["en-GB", "en-AU", "en-IE", "en-NZ", "en-IN"] {
            assert_eq!(word(&[language]), "Bin", "{language}");
        }
        for language in ["en-US", "en-CA", "en", "fr-FR"] {
            assert_eq!(word(&[language]), "Trash", "{language}");
        }
        assert_eq!(word(&["fr-FR", "en-GB"]), "Bin");
        assert_eq!(word(&[]), "Trash");
    }
}
