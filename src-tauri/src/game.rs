//! What a game's own page asks for, and what its menu does.

use std::path::Path;

use atelier_core::detect::direct::{self, NeedsStore};
use atelier_core::detect::is_address;
use atelier_core::library::{Edit, GamePage};
use atelier_core::metadata::{Details, Reviews};
use atelier_core::source::Source;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::commands::Database;
use crate::details::{self, PageState};
use crate::scan::{self, Scanner};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    game: GamePage,
    details: Option<Details>,
    reviews: Option<Reviews>,
    state: PageState,
    /// Whether the game's store is on this PC, once a scan has looked.
    store: Option<scan::State>,
}

/// Everything known about a game now. If more can be downloaded, a
/// `details-changed` event says when to ask again.
#[tauri::command(async)]
pub fn open_page(
    id: i64,
    app: AppHandle,
    database: State<'_, Database>,
    scanner: State<'_, Scanner>,
) -> Result<Option<Page>, String> {
    let state = details::state(&app, id);
    database.with(|store| {
        let Some(game) = store.game(id)? else {
            return Ok(None);
        };
        Ok(Some(Page {
            store: scanner.state_of(game.row.source),
            game,
            details: store.details(id)?.and_then(|saved| saved.value),
            reviews: store.reviews(id)?.and_then(|saved| saved.value),
            state,
        }))
    })
}

/// Tries again after a failed download.
#[tauri::command(async)]
pub fn retry_details(id: i64, app: AppHandle) {
    details::request(&app, id);
}

#[tauri::command(async)]
pub fn set_favorite(
    id: i64,
    on: bool,
    app: AppHandle,
    database: State<'_, Database>,
) -> Result<(), String> {
    database.with(|store| store.set_favorite(id, on))?;
    let _ = app.emit("library-changed", ());
    Ok(())
}

#[tauri::command(async)]
pub fn set_hidden(
    id: i64,
    on: bool,
    app: AppHandle,
    database: State<'_, Database>,
) -> Result<(), String> {
    database.with(|store| store.set_hidden(id, on))?;
    let _ = app.emit("library-changed", ());
    Ok(())
}

#[tauri::command(async)]
pub fn edit_game(
    id: i64,
    edit: Edit,
    app: AppHandle,
    database: State<'_, Database>,
) -> Result<(), String> {
    if edit.title.trim().is_empty() {
        return Err("Give the game a name.".into());
    }
    if database.with(|store| store.edit(id, &edit))? {
        details::request(&app, id);
    }
    let _ = app.emit("library-changed", ());
    Ok(())
}

#[tauri::command(async)]
pub fn open_folder(id: i64, database: State<'_, Database>) -> Result<(), String> {
    let game = database
        .with(|store| store.game(id))?
        .ok_or("This game isn’t installed anymore.")?;
    let folder = game.install_dir.or_else(|| {
        crate::files::program_folder(&game.target).map(|folder| folder.display().to_string())
    });
    match folder {
        Some(folder) if Path::new(&folder).is_dir() => std::process::Command::new("explorer.exe")
            .arg(folder)
            .spawn()
            .map(drop)
            .map_err(|error| format!("The folder couldn’t be opened: {error}")),
        _ => Err("Atelier doesn’t know this game’s folder.".into()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectStart {
    on: bool,
    /// Why it can't start without its store, if so.
    needs_store: Option<NeedsStore>,
    /// It may open Steam by itself all the same.
    may_open_store: bool,
    /// The program that would start.
    program: Option<String>,
}

/// Whether a game can start without its store. `None` for games that always
/// do: GOG's, and those the user added.
#[tauri::command(async)]
pub fn direct_start(id: i64, database: State<'_, Database>) -> Result<Option<DirectStart>, String> {
    let Some(game) = database.with(|store| store.game(id))? else {
        return Ok(None);
    };
    let has_store = matches!(game.row.source, Source::Steam | Source::Epic);
    let Some(folder) = game
        .install_dir
        .filter(|_| has_store && is_address(&game.target))
    else {
        return Ok(None);
    };
    let found = direct::check(Path::new(&folder), &game.row.title);
    Ok(Some(DirectStart {
        on: game.direct_start && found.needs_store.is_none(),
        needs_store: found.needs_store,
        may_open_store: found.may_open_store,
        program: found.program.map(|program| program.display().to_string()),
    }))
}

#[tauri::command(async)]
pub fn set_direct_start(id: i64, on: bool, database: State<'_, Database>) -> Result<(), String> {
    database.with(|store| store.set_direct_start(id, on))
}
