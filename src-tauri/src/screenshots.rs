//! "Your screenshots" on a game's page. The files stay where Steam and Game
//! Bar put them: Atelier reads them and never changes them.

use std::path::PathBuf;

use atelier_core::detect::steam;
use atelier_core::paths;
use atelier_core::screenshots::{self, Shot};
use atelier_core::source::Source;
use serde::Serialize;
use tauri::State;

use crate::commands::{Database, STEAM_FOLDER};
use crate::game;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screenshot {
    key: String,
    taken_at: i64,
}

/// The newest first.
#[tauri::command(async)]
pub fn screenshots(id: i64, database: State<'_, Database>) -> Result<Vec<Screenshot>, String> {
    let shots = find(&database, id)?;
    forget_deleted(id, &shots);
    Ok(shots
        .into_iter()
        .map(|shot| Screenshot {
            key: shot.key,
            taken_at: shot.taken_at,
        })
        .collect())
}

#[tauri::command(async)]
pub fn open_screenshots_folder(id: i64, database: State<'_, Database>) -> Result<(), String> {
    let shots = find(&database, id)?;
    let folder = shots
        .first()
        .and_then(|shot| shot.file.parent())
        .ok_or("There are no screenshots of this game anymore.")?;
    game::show_folder(folder)
}

/// The file behind a key. Only ever one of this game's screenshots, so the page
/// can't ask for anything else on the PC.
pub fn file(database: &Database, id: i64, key: &str) -> Option<PathBuf> {
    find(database, id)
        .ok()?
        .into_iter()
        .find(|shot| shot.key == key)
        .map(|shot| shot.file)
}

fn find(database: &Database, id: i64) -> Result<Vec<Shot>, String> {
    let (game, played, steam_folder) = database.with(|store| {
        Ok((
            store.launch_info(id)?,
            store.play_times(id)?,
            store.setting(STEAM_FOLDER)?,
        ))
    })?;
    let Some(game) = game else {
        return Ok(Vec::new());
    };
    let mut shots = Vec::new();
    if game.source == Source::Steam
        && let Some(appid) = game.target.rsplit('/').next()
        && let Some(account) = steam_folder
            .map(PathBuf::from)
            .or_else(steam::find)
            .and_then(|root| steam::account_folder(&root))
    {
        shots.extend(screenshots::steam(&account, appid));
    }
    if let Some(folder) = screenshots::game_bar_folder() {
        shots.extend(screenshots::game_bar(&folder, &game.title, &played));
    }
    screenshots::sort(&mut shots);
    Ok(shots)
}

/// Deletes Atelier's small copies of screenshots the user has deleted.
fn forget_deleted(id: i64, shots: &[Shot]) {
    let prefix = format!("{id}-shot-");
    for entry in paths::cover_cache()
        .and_then(|folder| std::fs::read_dir(folder).ok())
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(rest) = name.strip_prefix(&prefix)
            && !shots.iter().any(|shot| rest.starts_with(&shot.key))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
