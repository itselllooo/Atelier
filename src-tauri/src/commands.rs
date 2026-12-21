//! The database, settings, and small commands the interface uses.

use std::sync::{Mutex, MutexGuard, PoisonError};

use atelier_core::paths;
use atelier_core::store::{Store, StoreError};
use atelier_core::theme::Theme;
use serde::{Deserialize, Serialize};
use tauri::{State, WebviewWindow};

use crate::{memory, window};

/// Look for new games each time Atelier starts.
pub const SCAN_ON_START: &str = "scan_on_start";
/// Close the window when a game starts (otherwise minimize it).
pub const CLOSE_ON_PLAY: &str = "close_on_play";
/// Set after the first scan, which always runs.
pub const SCANNED_ONCE: &str = "scanned_once";
/// Where Steam is, when the user pointed Atelier to it.
pub const STEAM_FOLDER: &str = "steam_folder";

/// The database, or why it couldn't be opened. Without it the launcher still
/// runs on default settings, and the interface says changes won't be kept.
pub struct Database(Result<Mutex<Store>, String>);

impl Database {
    pub fn open() -> Self {
        let store = paths::database_file()
            .ok_or(StoreError::NoDataFolder)
            .and_then(|file| Store::open(&file));
        Self(store.map(Mutex::new).map_err(|error| error.to_string()))
    }

    pub fn theme(&self) -> Theme {
        self.with(|store| store.theme()).unwrap_or_default()
    }

    /// Runs `work` with the database. Errors come back as text for the
    /// interface.
    pub fn with<T>(&self, work: impl FnOnce(&Store) -> Result<T, StoreError>) -> Result<T, String> {
        let store = self.store()?;
        work(&store).map_err(|error| error.to_string())
    }

    fn store(&self) -> Result<MutexGuard<'_, Store>, String> {
        match &self.0 {
            Ok(store) => Ok(store.lock().unwrap_or_else(PoisonError::into_inner)),
            Err(reason) => Err(reason.clone()),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Startup {
    /// Set when settings and games can't be read or saved.
    database_error: Option<String>,
    scan_on_start: bool,
    close_on_play: bool,
}

#[tauri::command(async)]
pub fn startup(database: State<'_, Database>) -> Startup {
    let flags = database.with(|store| {
        Ok((
            store.flag(SCAN_ON_START, true)?,
            store.flag(CLOSE_ON_PLAY, true)?,
        ))
    });
    match flags {
        Ok((scan_on_start, close_on_play)) => Startup {
            database_error: None,
            scan_on_start,
            close_on_play,
        },
        Err(reason) => Startup {
            database_error: Some(reason),
            scan_on_start: true,
            close_on_play: true,
        },
    }
}

#[tauri::command(async)]
pub fn set_theme(
    theme: Theme,
    webview: WebviewWindow,
    database: State<'_, Database>,
) -> Result<(), String> {
    window::paint_background(&webview, theme);
    database.with(|store| store.set_theme(theme))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Flag {
    ScanOnStart,
    CloseOnPlay,
}

#[tauri::command(async)]
pub fn set_flag(flag: Flag, on: bool, database: State<'_, Database>) -> Result<(), String> {
    let key = match flag {
        Flag::ScanOnStart => SCAN_ON_START,
        Flag::CloseOnPlay => CLOSE_ON_PLAY,
    };
    database.with(|store| store.set_flag(key, on))
}

/// Bytes of memory used by the launcher, its WebView2 processes and the helper.
#[tauri::command(async)]
pub fn memory_in_use() -> Option<u64> {
    memory::in_use()
}
