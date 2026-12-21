//! The database, settings, and small commands the interface uses.

use std::sync::{Mutex, MutexGuard, PoisonError};

use atelier_core::paths;
use atelier_core::playtime::COUNT_PLAYTIME;
use atelier_core::store::{Store, StoreError};
use atelier_core::theme::Theme;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State, WebviewWindow};

use crate::{details, helper, window};

/// Look for new games each time Atelier starts.
pub const SCAN_ON_START: &str = "scan_on_start";
/// Close the window when a game starts (otherwise minimize it).
pub const CLOSE_ON_PLAY: &str = "close_on_play";
/// Small movements in the interface, and the intro.
pub const ANIMATIONS: &str = "animations";
/// Set after the first scan, which always runs.
pub const SCANNED_ONCE: &str = "scanned_once";
/// When the last scan finished.
pub const SCANNED_AT: &str = "scanned_at";
/// Download artwork, details and reviews.
pub const DOWNLOADS: &str = "downloads";
/// Folders with games the user added by hand, one per line.
pub const LIBRARY_FOLDERS: &str = "library_folders";
/// The user's own key, encrypted.
pub const STEAMGRIDDB_KEY: &str = "steamgriddb_key";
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
    downloads: bool,
    count_playtime: bool,
    animations: bool,
}

#[tauri::command(async)]
pub fn startup(database: State<'_, Database>) -> Startup {
    let flags = database.with(|store| {
        Ok((
            store.flag(SCAN_ON_START, true)?,
            store.flag(CLOSE_ON_PLAY, true)?,
            store.flag(DOWNLOADS, true)?,
            store.flag(COUNT_PLAYTIME, true)?,
            store.flag(ANIMATIONS, true)?,
        ))
    });
    match flags {
        Ok((scan_on_start, close_on_play, downloads, count_playtime, animations)) => Startup {
            database_error: None,
            scan_on_start,
            close_on_play,
            downloads,
            count_playtime,
            animations,
        },
        Err(reason) => Startup {
            database_error: Some(reason),
            scan_on_start: true,
            close_on_play: true,
            downloads: true,
            count_playtime: true,
            animations: true,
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
    Downloads,
    CountPlaytime,
    Animations,
}

#[tauri::command(async)]
pub fn set_flag(
    flag: Flag,
    on: bool,
    app: AppHandle,
    database: State<'_, Database>,
) -> Result<(), String> {
    let key = match flag {
        Flag::ScanOnStart => SCAN_ON_START,
        Flag::CloseOnPlay => CLOSE_ON_PLAY,
        Flag::Downloads => DOWNLOADS,
        Flag::CountPlaytime => COUNT_PLAYTIME,
        Flag::Animations => ANIMATIONS,
    };
    database.with(|store| store.set_flag(key, on))?;
    match flag {
        Flag::Downloads if on => details::request_rest(&app),
        Flag::Downloads => details::stop(&app),
        Flag::CountPlaytime if on => helper::turn_on(),
        Flag::CountPlaytime => helper::turn_off(),
        _ => {}
    }
    Ok(())
}
