//! Which apps can open a file, as macOS has it.

use std::path::{Path, PathBuf};

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};

/// The one that usually opens it, then the others by name.
#[must_use]
pub fn that_open(file: &Path) -> Vec<PathBuf> {
    let Some(file) = file.to_str() else {
        return Vec::new();
    };
    let url = NSURL::fileURLWithPath(&NSString::from_str(file));
    let workspace = NSWorkspace::sharedWorkspace();
    let path = |app: &NSURL| Some(PathBuf::from(app.path()?.to_string()));
    let usual = workspace
        .URLForApplicationToOpenURL(&url)
        .and_then(|app| path(&app));
    let others = workspace.URLsForApplicationsToOpenURL(&url);
    in_order(usual, others.iter().filter_map(|app| path(&app)).collect())
}

/// Whether the Finder shows a folder as one file, as it does an app.
#[must_use]
pub fn is_package(folder: &Path) -> bool {
    let path = folder.to_str().map(NSString::from_str);
    path.is_some_and(|path| NSWorkspace::sharedWorkspace().isFilePackageAtPath(&path))
}

fn in_order(usual: Option<PathBuf>, mut others: Vec<PathBuf>) -> Vec<PathBuf> {
    others.retain(|app| Some(app) != usual.as_ref());
    others.sort_by_key(|app| name(app).to_lowercase());
    // The same app can be on the Mac twice. The first will do.
    others.dedup_by_key(|app| name(app));
    usual.into_iter().chain(others).collect()
}

#[must_use]
pub fn name(app: &Path) -> String {
    app.file_stem()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{in_order, is_package, that_open};

    #[test]
    fn the_usual_app_comes_first_and_nothing_twice() {
        let app = |path: &str| PathBuf::from(path);
        let others = [
            "/b/Preview.app",
            "/a/xcode.app",
            "/a/Atom.app",
            "/a/Preview.app",
        ];
        let others = others.map(app).to_vec();
        assert_eq!(
            in_order(Some(app("/a/xcode.app")), others),
            ["/a/xcode.app", "/a/Atom.app", "/b/Preview.app"].map(app)
        );
    }

    #[test]
    fn something_on_every_mac_opens_text() -> Result<(), std::io::Error> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("notes.txt");
        std::fs::write(&file, "hello")?;
        assert!(!that_open(&file).is_empty());
        Ok(())
    }

    #[test]
    fn an_app_is_shown_as_a_file_and_a_folder_is_not() -> Result<(), std::io::Error> {
        let folder = tempfile::tempdir()?;
        for (name, expected) in [("Atlas.app", true), ("notes 1.2", false), ("films", false)] {
            let path = folder.path().join(name);
            std::fs::create_dir(&path)?;
            assert_eq!(is_package(&path), expected, "{name}");
        }
        Ok(())
    }
}
