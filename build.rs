//! Stamps the build date for the About window.

use std::process::Command;

fn main() {
    // Only when something changed, so checking and testing stay quick.
    for path in ["src", "Cargo.toml", "Cargo.lock"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let date = Command::new("date").arg("+%-d %B %Y, %H:%M").output();
    let date = date
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok());
    let date = date.unwrap_or_else(|| "on an unknown date".to_owned());
    println!("cargo:rustc-env=BUILD_DATE={}", date.trim());
}
