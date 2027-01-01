//! Everything that only works on a Mac: reading folders, the drives, the
//! menus, the Trash and the Finder. The rest of midden knows it as `system`.

pub mod apps;
pub mod connection;
mod disk;
mod finder;
mod language;
pub mod listing;
mod menu;
mod protected;
pub mod quick_look;
pub mod volumes;
mod window_place;

use std::env;
use std::path::{Path, PathBuf};

use crate::app::Mac;
use crate::cache::Cache;
use crate::log;
use crate::records::Records;
use crate::settings::Store;

pub use disk::MacDisk;
pub use language::{spellings, trash as name_of_trash};
pub use menu::Menus;
pub use protected::refusal;
pub use window_place::remember_window_place;

/// The Mac this is running on. `None` if there is no home folder.
#[must_use]
pub fn this_mac() -> Option<Mac> {
    let home = env::home_dir()?;
    let settings = home.join("Library/Application Support/midden/settings.toml");
    let records = home.join("Library/Application Support/midden/scan-history.toml");
    let log = start_log(&home);
    Some(Mac {
        log,
        store: Store::new(settings),
        scans: Cache::new(home.join("Library/Caches/midden")),
        records: Records::new(records),
        home,
        disk: &MacDisk,
        drives: volumes::drives,
        reveal: finder::reveal,
        visit: finder::visit,
        open: finder::open,
        choose_app: || {
            let apps = rfd::FileDialog::new().add_filter("Apps", &["app"]);
            apps.set_directory("/Applications").pick_file()
        },
        quick_look: quick_look::show,
        trash: finder::trash,
        choose_folder: || rfd::FileDialog::new().pick_folder(),
    })
}

/// Where the log is, once it has been started. Without one midden still works.
#[must_use]
pub fn start_log(home: &Path) -> Option<PathBuf> {
    let log = home.join("Library/Logs/midden/midden.log");
    match log::start(&log) {
        Ok(()) => Some(log),
        Err(error) => {
            eprintln!("can't write {}: {error}", log.display());
            None
        }
    }
}
