use std::path::{Path, PathBuf};

use midden::query::{Query, matching, matching_in_scan};
use midden::tree::Tree;

fn query(folder: &str, part: &str, path: Option<&str>) -> Query {
    Query {
        folder: PathBuf::from(folder),
        part: part.to_owned(),
        path: path.map(PathBuf::from),
    }
}

#[test]
fn splits_a_path_into_a_folder_and_the_part_still_being_typed() {
    let home = Path::new("/Users/sam");
    let cases = [
        ("/", query("/", "", Some("/"))),
        ("/Vol", query("/", "Vol", Some("/Vol"))),
        ("/Volumes/", query("/Volumes", "", Some("/Volumes/"))),
        ("/Volumes/Ph", query("/Volumes", "Ph", Some("/Volumes/Ph"))),
        ("~", query("/Users/sam", "", Some("/Users/sam/"))),
        ("~/Do", query("/Users/sam", "Do", Some("/Users/sam/Do"))),
        ("docs", query("/Users/sam", "docs", None)),
        ("", query("/Users/sam", "", None)),
    ];
    for (text, expected) in cases {
        assert_eq!(Query::new(text, home), expected, "{text:?}");
    }
}

#[test]
fn the_best_match_comes_first_whatever_the_case() {
    let names = ["My Photos", "Photos old", "photos", "Music", ".photos"].map(str::to_owned);
    assert_eq!(
        matching(&names, "PHOTOS"),
        ["photos", "Photos old", "My Photos"]
    );
    assert_eq!(matching(&names, ".ph"), [".photos"]);
    assert_eq!(
        matching(&names, ""),
        ["Music", "My Photos", "photos", "Photos old"]
    );
}

#[test]
fn a_name_is_found_at_any_level_of_the_scan_largest_first() {
    let mut tree = Tree::new("/disk");
    let work = tree.add_folder(tree.top(), "work");
    let small = tree.add_folder(tree.top(), "target");
    let big = tree.add_folder(work, "target");
    let near = tree.add_folder(work, "old targets");
    tree.add_file(work, "target", 1000);
    tree.add_file(small, "a", 5);
    tree.add_file(big, "b", 50);
    tree.add_file(near, "c", 500);

    let [small, big, near] = [small, big, near].map(|folder| folder.node());
    assert_eq!(matching_in_scan(&tree, "target", 9), [big, small, near]);
    assert_eq!(matching_in_scan(&tree, "target", 1), [big]);
    assert!(matching_in_scan(&tree, "", 9).is_empty());
}
