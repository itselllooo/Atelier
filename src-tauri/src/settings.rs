//! What the Settings page shows and changes, besides simple switches.

use std::path::{Path, PathBuf};

use atelier_core::detect::direct;
use atelier_core::instance::Instance;
use atelier_core::library::HiddenGame;
use atelier_core::metadata::steamgriddb;
use atelier_core::paths;
use atelier_core::source::Source;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::HSTRING;

use crate::commands::{Database, LIBRARY_FOLDERS, SCANNED_AT, STEAMGRIDDB_KEY};
use crate::files::{self, Picker};
use crate::scan::{Scanner, State as StoreState};
use crate::{details, helper, net, secrets, startup};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreRow {
    source: Source,
    games: u32,
    /// `None` until the first scan of this session ends.
    state: Option<StoreState>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    path: String,
    games: usize,
    free_bytes: Option<u64>,
    missing: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    stores: Vec<StoreRow>,
    scanned_at: Option<i64>,
    folders: Vec<Folder>,
    artwork_bytes: u64,
    has_steamgriddb_key: bool,
    hidden: Vec<HiddenGame>,
    start_with_windows: bool,
    /// Playtime is only counted while the helper runs.
    helper_running: bool,
}

#[tauri::command(async)]
pub fn settings_overview(
    database: State<'_, Database>,
    scanner: State<'_, Scanner>,
) -> Result<Overview, String> {
    let (counts, hidden, places, folders, scanned_at, key) = database.with(|store| {
        Ok((
            store.counts()?,
            store.hidden_games()?,
            store.known_places()?,
            store.setting(LIBRARY_FOLDERS)?,
            store.setting(SCANNED_AT)?,
            store.setting(STEAMGRIDDB_KEY)?,
        ))
    })?;
    let stores = [Source::Steam, Source::Epic, Source::Gog, Source::Custom]
        .into_iter()
        .map(|source| StoreRow {
            source,
            games: counts.get(&source).copied().unwrap_or(0),
            state: scanner.state_of(source),
        })
        .collect();
    let folders = split(folders)
        .into_iter()
        .map(|path| {
            let prefix = format!("{}\\", path.to_lowercase().trim_end_matches('\\'));
            Folder {
                games: places.iter().filter(|p| p.starts_with(&prefix)).count(),
                free_bytes: free_space(&path),
                missing: !Path::new(&path).is_dir(),
                path,
            }
        })
        .collect();
    Ok(Overview {
        stores,
        scanned_at: scanned_at.and_then(|at| at.parse().ok()),
        folders,
        artwork_bytes: artwork_folders().iter().map(|dir| size(dir)).sum(),
        has_steamgriddb_key: key.is_some(),
        hidden,
        start_with_windows: startup::is_on(),
        helper_running: Instance::is_running(helper::NAME),
    })
}

#[tauri::command(async)]
pub fn set_start_with_windows(on: bool) -> Result<(), String> {
    startup::set(on)
}

/// Folders are stored one per line: a path can't contain a line break.
fn split(folders: Option<String>) -> Vec<String> {
    folders
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Lets the user add a folder with games. False if they cancel.
#[tauri::command(async)]
pub fn add_library_folder(
    window: WebviewWindow,
    database: State<'_, Database>,
) -> Result<bool, String> {
    let Some(folder) = files::pick(crate::native_handle(&window), Picker::Library) else {
        return Ok(false);
    };
    let mut folders = split(database.with(|store| store.setting(LIBRARY_FOLDERS))?);
    if !folders
        .iter()
        .any(|known| known.eq_ignore_ascii_case(&folder))
    {
        folders.push(folder);
        database.with(|store| store.set_setting(LIBRARY_FOLDERS, &folders.join("\n")))?;
    }
    Ok(true)
}

/// Only forgets the folder. Nothing in it is touched.
#[tauri::command(async)]
pub fn remove_library_folder(path: String, database: State<'_, Database>) -> Result<(), String> {
    let mut folders = split(database.with(|store| store.setting(LIBRARY_FOLDERS))?);
    folders.retain(|folder| *folder != path);
    database.with(|store| store.set_setting(LIBRARY_FOLDERS, &folders.join("\n")))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundOnPc {
    name: String,
    file: String,
}

/// Programs in the library folders that aren't in the library yet: one per
/// folder inside them.
#[tauri::command(async)]
pub fn found_on_pc(database: State<'_, Database>) -> Result<Vec<FoundOnPc>, String> {
    const MOST: usize = 20;
    let (folders, known) =
        database.with(|store| Ok((store.setting(LIBRARY_FOLDERS)?, store.known_places()?)))?;
    let mut found = Vec::new();
    for folder in split(folders) {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for game in entries.flatten().map(|entry| entry.path()) {
            let path = game.display().to_string().to_lowercase();
            // Either the whole folder is a known game, or a known game's
            // program is inside it.
            let inside = format!("{path}\\");
            if !game.is_dir() || known.iter().any(|k| *k == path || k.starts_with(&inside)) {
                continue;
            }
            let name = game
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Some(program) = direct::check(&game, &name).program {
                found.push(FoundOnPc {
                    name,
                    file: program.display().to_string(),
                });
            }
            if found.len() == MOST {
                return Ok(found);
            }
        }
    }
    Ok(found)
}

fn free_space(path: &str) -> Option<u64> {
    let mut free = 0u64;
    // SAFETY: the path outlives the call and `free` is a valid place to write.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(path), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

fn artwork_folders() -> Vec<PathBuf> {
    [paths::cover_cache(), paths::downloads()]
        .into_iter()
        .flatten()
        .collect()
}

fn size(folder: &Path) -> u64 {
    std::fs::read_dir(folder).map_or(0, |entries| {
        entries
            .flatten()
            .filter_map(|entry| entry.metadata().ok())
            .filter(|meta| meta.is_file())
            .map(|meta| meta.len())
            .sum()
    })
}

/// Deletes Atelier's own copies of artwork. The stores' files and pictures the
/// user chose are somewhere else and stay.
#[tauri::command(async)]
pub fn clear_artwork(app: AppHandle, database: State<'_, Database>) -> Result<(), String> {
    for folder in artwork_folders() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    database.with(|store| store.forget_downloads())?;
    let _ = app.emit("library-changed", ());
    details::request_rest(&app);
    Ok(())
}

/// Saves the user's SteamGridDB key, after checking that it works. An empty
/// key removes it.
#[tauri::command(async)]
pub fn set_steamgriddb_key(
    key: String,
    app: AppHandle,
    database: State<'_, Database>,
) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return database.with(|store| store.remove_setting(STEAMGRIDDB_KEY));
    }
    let answer = net::text_with_key(&steamgriddb::search_url("Portal 2"), key);
    match answer {
        Ok(text) => steamgriddb::game(&text).map(drop)?,
        Err(net::Error::Status(401 | 403)) => {
            return Err(
                "SteamGridDB doesn’t accept this key. Copy it again from your profile.".into(),
            );
        }
        Err(net::Error::Offline) => {
            return Err("There’s no internet connection, so the key can’t be checked.".into());
        }
        Err(_) => return Err("SteamGridDB didn’t answer. Try again later.".into()),
    }
    let locked = secrets::lock(key).ok_or("Windows couldn’t encrypt the key.")?;
    database.with(|store| store.set_setting(STEAMGRIDDB_KEY, &locked))?;
    // Games without a cover get another chance.
    for id in database.with(|store| store.without_cover())? {
        details::request(&app, id);
    }
    Ok(())
}
