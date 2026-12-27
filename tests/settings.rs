use std::error::Error;
use std::fs;
use std::path::Path;

use midden::settings::{Settings, Store};
use tempfile::tempdir;

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn settings_come_back_as_they_were_saved() -> TestResult {
    let folder = tempdir()?;
    let file = folder.path().join("midden/settings.toml");
    let mut store = Store::new(file);
    let mut settings = store.load()?;
    assert_eq!(settings, Settings::default());

    settings.toggle_favourite(Path::new("/Volumes/Photos/it's \"2020\""));
    settings.toggle_favourite(Path::new("/Users/sam"));
    settings.toggle_favourite(Path::new("/Users/sam"));
    settings.shows_list = false;
    store.save(&settings)?;
    assert_eq!(store.load()?, settings);
    assert_eq!(settings.favourites.len(), 1);
    Ok(())
}

#[test]
fn a_file_it_cannot_understand_is_never_overwritten() -> TestResult {
    let folder = tempdir()?;
    let file = folder.path().join("settings.toml");
    fs::write(&file, "favourites = oops")?;
    let mut store = Store::new(file.clone());
    assert!(store.load().is_err());
    store.save(&Settings::default())?;
    assert_eq!(fs::read_to_string(&file)?, "favourites = oops");
    Ok(())
}
