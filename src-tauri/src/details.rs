//! Asks the stores about games, one game at a time on one background thread.
//!
//! A game whose page is open goes first. After a scan the rest of the library
//! follows slowly, once: that finds covers for games without any, and entries
//! that aren't games. When everything has been asked, the thread sleeps.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use atelier_core::library::{Artwork, CoverChoice, GamePage};
use atelier_core::metadata::{Details, Reviews, epic, steam, steamgriddb};
use atelier_core::source::Source;
use atelier_core::{log, paths};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::{DOWNLOADS, Database, SETUP_DONE, STEAMGRIDDB_KEY};
use crate::net::{self, Error};
use crate::secrets;

/// Steam allows about 200 requests in 5 minutes.
const PAUSE: Duration = Duration::from_millis(2500);
/// Ask again after a week, when the page is opened.
const FRESH: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PageState {
    Ready,
    Loading,
    /// No connection, and nothing saved from before.
    Offline,
    /// The store didn't answer properly. Trying later may work.
    Unavailable,
    /// The stores were asked and know nothing about this game.
    Nothing,
    /// The user turned downloads off.
    Off,
}

#[derive(Default)]
pub struct Fetcher {
    work: Mutex<Work>,
    wake: Condvar,
}

#[derive(Default)]
struct Work {
    started: bool,
    /// Games whose page is open.
    first: VecDeque<i64>,
    /// The rest of the library.
    later: VecDeque<i64>,
    failed: HashMap<i64, PageState>,
}

impl Fetcher {
    fn lock(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, app: &AppHandle, change: impl FnOnce(&mut Work)) {
        let mut work = self.lock();
        change(&mut work);
        if !work.started {
            work.started = true;
            let app = app.clone();
            let thread = std::thread::Builder::new().name("details".into());
            if let Err(error) = thread.spawn(move || run(&app)) {
                work.started = false;
                log::write(&format!("Details can't be downloaded: {error}"));
            }
        }
        self.wake.notify_one();
    }
}

/// Nothing is asked before the setup pages, where the user can say no.
fn downloads_on(app: &AppHandle) -> bool {
    app.state::<Database>()
        .with(|store| Ok(store.flag(DOWNLOADS, true)? && store.flag(SETUP_DONE, false)?))
        .unwrap_or(false)
}

/// Fetches one game's details soon, before everything else.
pub fn request(app: &AppHandle, id: i64) {
    if downloads_on(app) {
        app.state::<Fetcher>().add(app, |work| {
            work.failed.remove(&id);
            work.later.retain(|&other| other != id);
            if !work.first.contains(&id) {
                work.first.push_back(id);
            }
        });
    }
}

/// Fetches details for every game nobody asked about yet, slowly.
pub fn request_rest(app: &AppHandle) {
    if !downloads_on(app) {
        return;
    }
    let games = app
        .state::<Database>()
        .with(|store| store.without_details())
        .unwrap_or_default();
    if !games.is_empty() {
        app.state::<Fetcher>()
            .add(app, |work| work.later = games.into());
    }
}

/// Drops what's waiting, when the user turns downloads off.
pub fn stop(app: &AppHandle) {
    let fetcher = app.state::<Fetcher>();
    let mut work = fetcher.lock();
    work.first.clear();
    work.later.clear();
}

/// What a game's page can show now. Asks for news if there's nothing yet, or
/// if it's old.
pub fn state(app: &AppHandle, id: i64) -> PageState {
    let saved = app
        .state::<Database>()
        .with(|store| store.details(id))
        .ok()
        .flatten();
    let on = downloads_on(app);
    let failed = app.state::<Fetcher>().lock().failed.get(&id).copied();
    let incomplete = saved
        .as_ref()
        .is_none_or(|saved| is_old(saved.at) || needs_reviews(app, id, saved.value.as_ref()));
    if on && incomplete && failed.is_none() {
        request(app, id);
    }
    match (saved, failed) {
        (Some(saved), _) if saved.value.is_some() => PageState::Ready,
        (Some(saved), _) if saved.at > 0 => PageState::Nothing,
        (_, _) if !on => PageState::Off,
        (_, Some(failure)) => failure,
        (_, None) => PageState::Loading,
    }
}

fn is_old(at: i64) -> bool {
    crate::now() - at > FRESH
}

/// The rest of the library is asked about without reviews: those only matter
/// once someone opens the page.
fn needs_reviews(app: &AppHandle, id: i64, details: Option<&Details>) -> bool {
    details.is_some_and(|details| details.steam_appid.is_some())
        && app
            .state::<Database>()
            .with(|store| store.reviews(id))
            .is_ok_and(|saved| saved.is_none_or(|saved| saved.value.is_none()))
}

fn run(app: &AppHandle) {
    let fetcher = app.state::<Fetcher>();
    loop {
        let (id, urgent) = {
            let mut work = fetcher.lock();
            loop {
                if let Some(id) = work.first.pop_front() {
                    break (id, true);
                }
                if let Some(id) = work.later.pop_front() {
                    break (id, false);
                }
                work = fetcher
                    .wake
                    .wait(work)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        if let Err(error) = fetch(app, id, urgent) {
            let state = if error == Error::Offline {
                PageState::Offline
            } else {
                PageState::Unavailable
            };
            let mut work = fetcher.lock();
            // No point in asking about the rest now. The next scan will.
            work.later.clear();
            if urgent {
                work.failed.insert(id, state);
            }
            drop(work);
            log::write(&format!(
                "Details for game {id} couldn't be downloaded: {error}"
            ));
        }
        let _ = app.emit("details-changed", id);
        if !urgent {
            // Waits, unless someone opens a page.
            let work = fetcher.lock();
            let _ = fetcher
                .wake
                .wait_timeout_while(work, PAUSE, |work| work.first.is_empty());
        }
    }
}

fn fetch(app: &AppHandle, id: i64, with_reviews: bool) -> Result<(), Error> {
    let database = app.state::<Database>();
    let Ok(Some(game)) = database.with(|store| store.game(id)) else {
        return Ok(());
    };
    let saved = database.with(|store| store.details(id)).ok().flatten();
    if let Some(details) = saved
        .filter(|saved| !is_old(saved.at))
        .and_then(|saved| saved.value)
        && needs_reviews(app, id, Some(&details))
    {
        return if with_reviews {
            fetch_reviews(app, id, &details)
        } else {
            Ok(())
        };
    }
    let details = ask(&game)?;
    let was_software = details.as_ref().is_some_and(|details| details.software);
    match database.with(|store| store.save_details(id, details.as_ref(), crate::now())) {
        Ok(false) => {}
        // The new pictures may be fewer than the old ones.
        Ok(true) => forget_pictures(id),
        Err(error) => log::write(&format!("Details couldn't be saved: {error}")),
    }
    let details = details.unwrap_or_default();
    let new_art = download_art(app, &game, &details.art);
    if new_art || was_software {
        let _ = app.emit("library-changed", ());
    }

    if with_reviews {
        fetch_reviews(app, id, &details)?;
    }
    Ok(())
}

fn fetch_reviews(app: &AppHandle, id: i64, details: &Details) -> Result<(), Error> {
    let Some(appid) = &details.steam_appid else {
        return Ok(());
    };
    // An answer that can't be read counts as "no reviews", not as a reason to
    // ask again each time the page opens.
    let reviews =
        steam::reviews(&net::text(&steam::reviews_url(appid))?).unwrap_or_else(|problem| {
            log::write(&format!("Steam's reviews can't be read: {problem}"));
            Reviews::default()
        });
    let _ = app
        .state::<Database>()
        .with(|store| store.save_reviews(id, &reviews));
    Ok(())
}

/// Everything the stores know about a game, or `None`.
fn ask(game: &GamePage) -> Result<Option<Details>, Error> {
    let from_epic = (game.row.source == Source::Epic)
        .then(|| epic::item_in_address(&game.target))
        .flatten()
        .and_then(|item| {
            let catalog = std::fs::read_to_string(epic::catalog_file()?).ok()?;
            epic::details(item, &catalog).ok().flatten()
        });
    let appid = match game.target.strip_prefix("steam://rungameid/") {
        Some(appid) if !appid.is_empty() && appid.bytes().all(|b| b.is_ascii_digit()) => {
            Some(appid.to_owned())
        }
        _ => {
            let answer = net::text(&steam::search_url(&game.row.title))?;
            steam::find_in_search(&game.row.title, &answer).unwrap_or_else(|problem| {
                log::write(&format!("Steam's search can't be read: {problem}"));
                None
            })
        }
    };
    let from_steam = match appid {
        Some(appid) => steam::details(&appid, &net::text(&steam::details_url(&appid))?)
            // Steam sometimes answers with an error page. That isn't "nothing".
            .map_err(|_| Error::Refused)?,
        None => None,
    };
    Ok(match (from_steam, from_epic) {
        (Some(mut steam), Some(mut epic)) => {
            // Epic's own artwork first: it's the version the user has.
            epic.art.cover.append(&mut steam.art.cover);
            epic.art.wide.append(&mut steam.art.wide);
            epic.art.hero.append(&mut steam.art.hero);
            steam.art = epic.art;
            Some(steam)
        }
        (steam, epic) => steam.or(epic),
    })
}

/// Downloads the pictures the store didn't leave on this PC. Returns whether
/// the library looks different now.
fn download_art(
    app: &AppHandle,
    game: &GamePage,
    links: &atelier_core::metadata::ArtLinks,
) -> bool {
    let database = app.state::<Database>();
    let id = game.row.id;
    let missing = |kind| {
        database
            .with(|store| store.artwork_source(id, kind))
            .is_ok_and(|source| source.is_none_or(|file| !Path::new(&file).is_file()))
    };
    let mut changed = false;
    for (kind, name, links) in [
        (Artwork::Cover, "cover", &links.cover),
        (Artwork::Wide, "wide", &links.wide),
        (Artwork::Hero, "hero", &links.hero),
    ] {
        let wanted = kind != Artwork::Cover || game.cover_choice == CoverChoice::Auto;
        if !wanted || !missing(kind) {
            continue;
        }
        let picture = links
            .iter()
            .find_map(|link| net::picture(link).ok())
            .or_else(|| {
                (kind == Artwork::Cover)
                    .then(|| cover_from_steamgriddb(app, &game.row.title))
                    .flatten()
            });
        if let Some(bytes) = picture
            && let Some(file) = save(&format!("{id}-{name}"), &bytes)
            && database
                .with(|store| store.save_picture(id, kind, &file))
                .is_ok()
        {
            changed |= kind != Artwork::Hero;
        }
    }
    changed
}

/// Only with the user's own key.
fn cover_from_steamgriddb(app: &AppHandle, title: &str) -> Option<Vec<u8>> {
    let key = app
        .state::<Database>()
        .with(|store| store.setting(STEAMGRIDDB_KEY))
        .ok()
        .flatten()
        .and_then(|locked| secrets::unlock(&locked))?;
    let find = || -> Result<Option<Vec<u8>>, String> {
        let ask = |url: &str| net::text_with_key(url, &key).map_err(|error| error.to_string());
        let Some(game) = steamgriddb::game(&ask(&steamgriddb::search_url(title))?)? else {
            return Ok(None);
        };
        let Some(link) = steamgriddb::cover(&ask(&steamgriddb::covers_url(game))?)? else {
            return Ok(None);
        };
        net::picture(&link)
            .map(Some)
            .map_err(|error| error.to_string())
    };
    find().unwrap_or_else(|problem| {
        log::write(&format!("SteamGridDB: {problem}"));
        None
    })
}

/// Deletes a game's downloaded pictures.
fn forget_pictures(id: i64) {
    if let Some(folder) = paths::downloads() {
        for name in ["cover", "wide", "hero"] {
            let _ = std::fs::remove_file(folder.join(format!("{id}-{name}.img")));
        }
    }
}

/// Writes a download to disk, whole or not at all.
pub fn save(name: &str, bytes: &[u8]) -> Option<String> {
    let folder = paths::downloads()?;
    std::fs::create_dir_all(&folder).ok()?;
    let file = folder.join(format!("{name}.img"));
    let partial = folder.join(format!("{name}.part"));
    std::fs::write(&partial, bytes).ok()?;
    std::fs::rename(&partial, &file).ok()?;
    Some(file.display().to_string())
}
