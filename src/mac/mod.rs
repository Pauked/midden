//! Everything that only works on a Mac: reading folders quickly, the drives, the
//! menus, the Trash and the Finder. The rest of midden knows it as `system`.

pub mod apps;
pub mod bulk;
mod disk;
mod finder;
mod language;
mod menu;
mod protected;
mod quick_look;
pub mod volumes;
mod window_place;

use std::env;

use crate::app::Mac;
use crate::cache::Cache;
use crate::log;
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
    let log = home.join("Library/Logs/midden/midden.log");
    // Worth knowing, but no reason not to start.
    let log = match log::start(&log) {
        Ok(()) => Some(log),
        Err(error) => {
            eprintln!("can't write {}: {error}", log.display());
            None
        }
    };
    Some(Mac {
        log,
        store: Store::new(settings),
        scans: Cache::new(home.join("Library/Caches/midden")),
        home,
        disk: &MacDisk,
        drives: volumes::drives,
        reveal: finder::reveal,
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
