//! Where Atelier keeps its files on this PC.

use std::path::PathBuf;

/// The app identifier. It must match `identifier` in `tauri.conf.json`, so the
/// database sits in the same folder as the WebView2 data and the uninstaller's
/// "delete app data" option covers both.
pub const IDENTIFIER: &str = "app.atelier.launcher";

/// Set by a development launcher for its helper, which is always a release
/// build and couldn't tell by itself.
pub const DEVELOPMENT: &str = "ATELIER_DEV";

/// Development builds use their own file, so testing never touches real data.
pub fn is_development() -> bool {
    cfg!(debug_assertions) || std::env::var_os(DEVELOPMENT).is_some()
}

/// The folder a test run keeps its data in, instead of the real one.
pub fn test_dir() -> Option<PathBuf> {
    std::env::var_os("ATELIER_DATA_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
}

/// `%LOCALAPPDATA%\app.atelier.launcher`, or `None` if Windows doesn't say
/// where local app data lives. The `ATELIER_DATA_DIR` environment variable
/// points it elsewhere, for tests.
pub fn data_dir() -> Option<PathBuf> {
    test_dir().or_else(|| {
        std::env::var_os("LOCALAPPDATA")
            .filter(|dir| !dir.is_empty())
            .map(|dir| PathBuf::from(dir).join(IDENTIFIER))
    })
}

pub fn database_file() -> Option<PathBuf> {
    let name = if is_development() {
        "atelier-dev.db"
    } else {
        "atelier.db"
    };
    data_dir().map(|dir| dir.join(name))
}

/// Resized artwork, made from the stores' own files and from downloads.
pub fn cover_cache() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("covers"))
}

/// Pictures as they were downloaded.
pub fn downloads() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("downloads"))
}
