//! Where the window was, and how big. macOS keeps this with the app's
//! preferences, and moves the window if the screen it was on has gone.

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_foundation::NSString;

/// Puts the window where it was last time, and notes where it goes from now on.
/// Only for the main thread, once there is a window.
pub fn remember_window_place() {
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let windows = NSApplication::sharedApplication(main_thread).windows();
    if let Some(window) = windows.iter().next() {
        let name = NSString::from_str("main");
        // The first time there is nowhere to put it back to.
        window.setFrameUsingName(&name);
        window.setFrameAutosaveName(&name);
    }
}
