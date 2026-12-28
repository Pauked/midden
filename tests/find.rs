//! What is found by name, and how much of it is where.

use std::ffi::OsStr;
use std::sync::atomic::AtomicBool;

use midden::find::{Found, Pattern};
use midden::tree::{NodeId, Tree};

type TestResult = Result<(), &'static str>;

/// `/disk` holds `films/holiday.mkv`, `films/notes.txt`, `films/Holiday
/// Extras/clip.MP4`, `films/Holiday Extras/holiday.txt` and `readme.md`.
fn disk() -> Tree {
    let mut tree = Tree::new("/disk/holiday");
    let films = tree.add_folder(tree.top(), "films");
    tree.add_file(films, "holiday.mkv", 500);
    tree.add_file(films, "notes.txt", 10);
    let extras = tree.add_folder(films, "Holiday Extras");
    tree.add_file(extras, "clip.MP4", 200);
    tree.add_file(extras, "holiday.txt", 7);
    tree.add_file(tree.top(), "readme.md", 3);
    tree.sort();
    tree
}

fn look(tree: &Tree, text: &str) -> Result<Found, &'static str> {
    let pattern = Pattern::new(text).ok_or("nothing to look for")?;
    Found::look(tree, &pattern, &AtomicBool::new(false)).ok_or("it stopped")
}

fn names(tree: &Tree, nodes: &[NodeId]) -> Vec<String> {
    let name = |&node| tree.name(node).to_string_lossy().into_owned();
    nodes.iter().map(name).collect()
}

fn matches(text: &str, name: &str) -> bool {
    Pattern::new(text).is_some_and(|pattern| pattern.matches(OsStr::new(name)))
}

#[test]
fn every_word_must_be_in_the_name_in_any_case_and_order() {
    assert!(matches("holiday", "My Holiday.mov"));
    assert!(matches("LISBON hol", "holiday in lisbon"));
    assert!(!matches("lisbon porto", "holiday in lisbon"));
    assert!(!matches("holiday snaps", "holiday"));
}

#[test]
fn any_one_ending_will_do() {
    assert!(matches(".mkv", "film.MKV"));
    assert!(matches("*.mkv", "film.mkv"));
    assert!(matches(".mkv .mp4", "clip.mp4"));
    assert!(matches("clip .mkv .mp4", "clip.mp4"));
    assert!(!matches("film .mkv .mp4", "clip.mp4"));
    assert!(!matches(".mkv", "film.mkv.part"));
    assert!(!matches(".mkv", "mkv"));
    assert!(matches(".gitignore", ".gitignore"));
}

#[test]
fn a_star_is_anything_and_the_rest_is_the_whole_name() {
    assert!(matches("blah*.pas", "BlahUnit.pas"));
    assert!(matches("blah*.pas", "blah.PAS"));
    assert!(!matches("blah*.pas", "MyBlah.pas"));
    assert!(!matches("blah*.pas", "blah.pas.bak"));
    // The same, said as two things.
    assert!(matches("blah* .pas", "blahunit.pas"));
    assert!(!matches("blah* .pas", "blahunit.dfm"));
    assert!(matches("*blah*", "my blah unit"));
    assert!(matches("*unit", "blah unit unit"));
    assert!(matches("a*b*c", "aXbXbXc"));
    assert!(!matches("a*b*c", "aXbXbX"));
    // Any one of several.
    assert!(matches("main*.pas test*.pas", "test1.pas"));
    assert!(matches(".gi*", ".gitignore"));
}

#[test]
fn a_question_mark_is_one_character() {
    assert!(matches("unit?.pas", "Unit1.pas"));
    assert!(!matches("unit?.pas", "Unit12.pas"));
    assert!(!matches("unit?.pas", "Unit.pas"));
    assert!(matches("caf?.txt", "Caf\u{e9}.txt"));
    assert!(matches("*.m?v", "film.mkv"));
}

#[test]
fn quotes_keep_a_space() {
    assert!(matches("\"my film*.mkv\"", "My Film (1927).mkv"));
    assert!(matches("\"two words\"", "some two words here"));
    assert!(!matches("\"two words\"", "words two"));
    // Still being typed, and as macOS may turn them.
    assert!(matches("\"two wor", "two words"));
    assert!(matches("“two words”", "two words"));
}

#[test]
fn accents_match_however_the_disk_holds_them() {
    assert!(matches("café", "Caf\u{e9}.txt"));
    assert!(matches("café", "Cafe\u{301}.txt"));
    assert!(matches("CAFE\u{301}", "caf\u{e9}"));
    assert!(matches("caf", "Caf\u{e9}"));
    assert!(!matches("café", "cafe"));
}

#[test]
fn nothing_to_look_for_is_not_everything() {
    for text in ["", "  ", "*", ".", "* .", "**", "*.", "\"", "\"\""] {
        assert!(Pattern::new(text).is_none(), "{text:?}");
    }
}

#[test]
fn a_folder_counts_in_full_and_what_is_in_it_only_once() -> TestResult {
    let tree = disk();
    let found = look(&tree, "holiday")?;
    let films = tree
        .folder_at("/disk/holiday/films".as_ref())
        .ok_or("gone")?;
    // The film, the folder and the text in it. The root doesn't count.
    assert_eq!(found.count_in(tree.root()), 3);
    assert_eq!(found.size(&tree, tree.root()), 707);
    assert_eq!(found.size(&tree, films), 707);
    assert!(!found.has(films));
    let extras = tree.item_holding(films, found.largest(&tree, films, 9)[1]);
    let extras = extras.ok_or("gone")?;
    assert!(found.has(extras));
    assert_eq!(found.count_in(extras), 1);
    assert_eq!(found.size(&tree, extras), 207);
    Ok(())
}

#[test]
fn the_largest_come_first_at_any_depth() -> TestResult {
    let tree = disk();
    let found = look(&tree, "holiday")?;
    let all = found.largest(&tree, tree.root(), 100);
    let expected = ["holiday.mkv", "Holiday Extras", "holiday.txt"];
    assert_eq!(names(&tree, &all), expected);
    let two = found.largest(&tree, tree.root(), 2);
    assert_eq!(names(&tree, &two), expected[..2]);
    Ok(())
}

#[test]
fn what_has_gone_is_not_found() -> TestResult {
    let mut tree = disk();
    let film = tree.node_at("/disk/holiday/films/holiday.mkv".as_ref());
    tree.remove(film.ok_or("gone already")?);
    let found = look(&tree, ".mkv")?;
    assert_eq!(found.count_in(tree.root()), 0);
    assert_eq!(found.size(&tree, tree.root()), 0);
    Ok(())
}

#[test]
fn it_stops_when_told_to() -> TestResult {
    let pattern = Pattern::new("holiday").ok_or("nothing to look for")?;
    assert!(Found::look(&disk(), &pattern, &AtomicBool::new(true)).is_none());
    Ok(())
}
