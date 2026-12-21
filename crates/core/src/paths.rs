//! Where Atelier keeps its files on this PC.

use std::path::PathBuf;

/// The app identifier. It must match `identifier` in `tauri.conf.json`, so the
/// database sits in the same folder as the WebView2 data and the uninstaller's
/// "delete app data" option covers both.
pub const IDENTIFIER: &str = "app.atelier.launcher";

/// Development builds use their own file, so testing never touches real data.
const DATABASE_FILE: &str = if cfg!(debug_assertions) {
    "atelier-dev.db"
} else {
    "atelier.db"
};

/// `%LOCALAPPDATA%\app.atelier.launcher`, or `None` if Windows doesn't say
/// where local app data lives. The `ATELIER_DATA_DIR` environment variable
/// points it elsewhere, for tests.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("ATELIER_DATA_DIR").filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    std::env::var_os("LOCALAPPDATA")
        .filter(|dir| !dir.is_empty())
        .map(|dir| PathBuf::from(dir).join(IDENTIFIER))
}

pub fn database_file() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(DATABASE_FILE))
}

/// Resized artwork, made from the stores' own files and from downloads.
pub fn cover_cache() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("covers"))
}

/// Pictures as they were downloaded.
pub fn downloads() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("downloads"))
}
