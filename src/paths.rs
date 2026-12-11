//! Where mimo keeps its files: `~/.config/mimo` and `~/.local/share/mimo`
//! (or the XDG variables) on Linux and macOS, `%APPDATA%\mimo` on Windows.

use std::path::PathBuf;

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn home() -> Option<PathBuf> {
    var("HOME").or_else(|| var("USERPROFILE"))
}

fn windows() -> Option<PathBuf> {
    if cfg!(windows) { var("APPDATA") } else { None }
}

/// The folder for the settings file.
pub fn config() -> Option<PathBuf> {
    let base = var("XDG_CONFIG_HOME")
        .or_else(windows)
        .or_else(|| home().map(|h| h.join(".config")))?;
    Some(base.join("mimo"))
}

/// The folder for the focus days.
pub fn data() -> Option<PathBuf> {
    let base = var("XDG_DATA_HOME")
        .or_else(windows)
        .or_else(|| home().map(|h| h.join(".local").join("share")))?;
    Some(base.join("mimo"))
}
