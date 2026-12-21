//! What the library page asks for.

use std::path::Path;

use atelier_core::instance::{LIBRARY_CHANGED, Signal};
use atelier_core::library::{GameRow, NewGame, Query};
use atelier_core::source::Source;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State, WebviewWindow};

use crate::commands::{Database, STEAM_FOLDER};
use crate::files::{self, FileProblem, GameFile, Picker};
use crate::scan::{self, Progress, Scanner, Status};

/// How many recently played games the page shows at most.
const RECENT: u32 = 4;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCount {
    source: Source,
    count: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    total: u32,
    favorites: u32,
    counts: Vec<SourceCount>,
    recent: Vec<GameRow>,
    /// Empty until the first scan of this session ends.
    sources: Vec<Status>,
    scanning: Option<Progress>,
}

#[tauri::command(async)]
pub fn library_overview(
    database: State<'_, Database>,
    scanner: State<'_, Scanner>,
) -> Result<Overview, String> {
    let (counts, recent, favorites) = database.with(|store| {
        Ok((
            store.counts()?,
            store.recent(RECENT)?,
            store.favorite_count()?,
        ))
    })?;
    let mut counts: Vec<SourceCount> = counts
        .into_iter()
        .map(|(source, count)| SourceCount { source, count })
        .collect();
    // Same order as the design: Steam, Epic, GOG, Xbox, then added games.
    counts.sort_by_key(|count| count.source as u8);
    Ok(Overview {
        total: counts.iter().map(|count| count.count).sum(),
        favorites,
        counts,
        recent,
        sources: scanner.statuses(),
        scanning: scanner.progress(),
    })
}

#[tauri::command(async)]
pub fn library_count(query: Query, database: State<'_, Database>) -> Result<u32, String> {
    database.with(|store| store.count(&query))
}

#[tauri::command(async)]
pub fn library_page(
    query: Query,
    offset: u32,
    limit: u32,
    database: State<'_, Database>,
) -> Result<Vec<GameRow>, String> {
    database.with(|store| store.page(&query, offset, limit.min(200)))
}

#[tauri::command]
pub fn refresh_library(app: AppHandle) {
    scan::start(&app);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PickerKind {
    Game,
    Picture,
    Folder,
}

/// Opens Windows' own file picker. `None` if the user cancels.
#[tauri::command(async)]
pub fn pick_file(kind: PickerKind, window: WebviewWindow) -> Option<String> {
    let picker = match kind {
        PickerKind::Game => Picker::Game,
        PickerKind::Picture => Picker::Picture,
        PickerKind::Folder => Picker::Folder,
    };
    let picked = files::pick(crate::native_handle(&window), picker);
    if matches!(picker, Picker::Picture) && picked.is_some() {
        crate::covers::set_preview(picked.as_deref());
    }
    picked
}

/// Reads a dropped or picked file and says what would be added.
#[tauri::command(async)]
pub fn inspect_game_file(
    path: String,
    database: State<'_, Database>,
) -> Result<GameFile, FileProblem> {
    let file = files::inspect(Path::new(&path))?;
    let duplicate = database
        .with(|store| store.find_added(&file.target))
        .map_err(|reason| FileProblem::new("Atelier can’t read its library", &reason))?;
    if duplicate.is_some() {
        return Err(FileProblem::new(
            &format!("{} is already in your library", file.name),
            "Choose a different file.",
        ));
    }
    Ok(file)
}

#[tauri::command(async)]
pub fn add_game(
    game: NewGame,
    app: AppHandle,
    database: State<'_, Database>,
) -> Result<i64, String> {
    if game.title.trim().is_empty() {
        return Err("Give the game a name.".into());
    }
    let id = database.with(|store| store.add_game(&game, crate::now()))?;
    let _ = app.emit("library-changed", ());
    Signal::send(LIBRARY_CHANGED);
    crate::details::request(&app, id);
    Ok(id)
}

#[tauri::command(async)]
pub fn remove_game(id: i64, app: AppHandle, database: State<'_, Database>) -> Result<(), String> {
    database.with(|store| store.remove_added(id))?;
    let _ = app.emit("library-changed", ());
    Signal::send(LIBRARY_CHANGED);
    Ok(())
}

/// Lets the user point Atelier to Steam's folder, then looks again.
#[tauri::command(async)]
pub fn find_steam(
    window: WebviewWindow,
    app: AppHandle,
    database: State<'_, Database>,
) -> Result<bool, String> {
    let Some(folder) = files::pick(crate::native_handle(&window), Picker::Folder) else {
        return Ok(false);
    };
    if !Path::new(&folder).join("steamapps").is_dir() {
        return Err("That folder doesn’t have Steam’s games in it. Choose the folder that has steam.exe in it.".into());
    }
    database.with(|store| store.set_setting(STEAM_FOLDER, &folder))?;
    scan::start(&app);
    Ok(true)
}
