//! What midden remembers between runs: favourites and how the window was left.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use eframe::egui::ThemePreference;
use serde::{Deserialize, Serialize};

use crate::colour::ColourBy;
use crate::history::History;
use crate::sort::Sort;

/// What the list is of.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Listed {
    /// What is directly in the folder on show.
    #[default]
    Folder,
    /// The largest files in it, at any depth.
    Biggest,
    /// What has changed in it since the scan before, at any depth.
    Changes,
    /// What was searched for in it, only for as long as the search.
    #[serde(skip)]
    Found,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// Whatever the Mac is set to.
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    #[must_use]
    pub fn theme(self) -> ThemePreference {
        match self {
            Self::System => ThemePreference::System,
            Self::Light => ThemePreference::Light,
            Self::Dark => ThemePreference::Dark,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub shows_list: bool,
    pub listed: Listed,
    pub sort: Sort,
    /// Free space and the rest, beside the files on a drive.
    pub shows_whole_disk: bool,
    pub list_width: u16,
    pub colour_by: ColourBy,
    /// About what the pointer rests on, beside it.
    pub shows_details: bool,
    /// The same above the list, where they stay in sight.
    pub shows_details_in_list: bool,
    pub favourites: Vec<PathBuf>,
    /// What was searched for before.
    pub searches: History,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            shows_list: true,
            listed: Listed::default(),
            sort: Sort::LargestFirst,
            shows_whole_disk: true,
            list_width: 260,
            colour_by: ColourBy::default(),
            shows_details: true,
            shows_details_in_list: false,
            favourites: Vec::new(),
            searches: History::default(),
        }
    }
}

impl Settings {
    /// Lists the biggest files, or the folder again.
    pub fn toggle_biggest(&mut self) {
        let is_listing = self.shows_list && self.listed == Listed::Biggest;
        self.listed = if is_listing {
            Listed::Folder
        } else {
            Listed::Biggest
        };
        self.shows_list = true;
    }

    #[must_use]
    pub fn is_favourite(&self, path: &Path) -> bool {
        self.favourites.iter().any(|favourite| favourite == path)
    }

    /// Adds a favourite, or removes it if it is one already.
    pub fn toggle_favourite(&mut self, path: &Path) {
        if self.is_favourite(path) {
            self.favourites.retain(|favourite| favourite != path);
        } else {
            self.favourites.push(path.to_owned());
        }
    }
}

/// Where the settings are kept. `None` forgets them, for tests.
#[derive(Debug, Default)]
pub struct Store(Option<PathBuf>);

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("can't read the settings in {path}: {source}. Changes won't be saved")]
    Read { path: PathBuf, source: io::Error },
    #[error("can't make sense of the settings in {path}, so changes won't be saved: {source}")]
    Parse {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },
    #[error("can't save the settings: {0}")]
    Write(#[from] io::Error),
    #[error("can't save the settings: {0}")]
    Encode(#[from] toml::ser::Error),
}

impl Store {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self(Some(path))
    }

    /// The usual settings if there is no file yet. A file that can't be read is
    /// left alone from then on, so that nothing in it is lost.
    pub fn load(&mut self) -> Result<Settings, SettingsError> {
        let Some(path) = &self.0 else {
            return Ok(Settings::default());
        };
        let loaded = match fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|source| SettingsError::Parse {
                path: path.clone(),
                source: Box::new(source),
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(source) => Err(SettingsError::Read {
                path: path.clone(),
                source,
            }),
        };
        if loaded.is_err() {
            self.0 = None;
        }
        loaded
    }

    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        let Some(path) = &self.0 else {
            return Ok(());
        };
        let text = toml::to_string(settings)?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        // Written beside it and moved into place, so a crash can't leave half.
        let unfinished = path.with_extension("toml.new");
        fs::write(&unfinished, text)?;
        fs::rename(&unfinished, path)?;
        Ok(())
    }
}
