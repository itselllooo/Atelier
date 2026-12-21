//! Looks through the stores in the background, one after another, and tells
//! the interface how far it got. It runs when Atelier starts (if that setting
//! is on) and when the user presses Refresh, never on its own.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use atelier_core::detect::{self, Outcome};
use atelier_core::instance::{LIBRARY_CHANGED, Signal};
use atelier_core::log;
use atelier_core::source::Source;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::{Database, SCANNED_AT, SCANNED_ONCE, STEAM_FOLDER};
use crate::details;

/// The stores, then the games the user added.
pub const STEPS: usize = Source::SCANNED.len() + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Found,
    NotInstalled,
    /// The store's games are listed, but its launcher is gone.
    LauncherMissing,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub source: Source,
    pub state: State,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Steps finished, out of `total`.
    pub done: usize,
    pub total: usize,
    pub current: Option<Source>,
    pub previous: Option<Source>,
}

#[derive(Default)]
pub struct Scanner(Mutex<ScanState>);

#[derive(Default)]
struct ScanState {
    progress: Option<Progress>,
    statuses: Vec<Status>,
}

impl Scanner {
    /// Where the scan is, or `None` when it isn't running.
    pub fn progress(&self) -> Option<Progress> {
        self.lock().progress.clone()
    }

    /// What the last scan found for each store.
    pub fn statuses(&self) -> Vec<Status> {
        self.lock().statuses.clone()
    }

    pub fn state_of(&self, source: Source) -> Option<State> {
        self.lock()
            .statuses
            .iter()
            .find(|status| status.source == source)
            .map(|status| status.state)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ScanState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_progress(&self, app: &AppHandle, progress: Option<Progress>) {
        self.lock().progress.clone_from(&progress);
        let _ = app.emit("scan-progress", progress);
    }
}

/// Starts a scan, unless one is already running.
pub fn start(app: &AppHandle) {
    let scanner = app.state::<Scanner>();
    {
        let mut state = scanner.lock();
        if state.progress.is_some() {
            return;
        }
        state.progress = Some(Progress {
            done: 0,
            total: STEPS,
            current: Some(Source::SCANNED[0]),
            previous: None,
        });
    }
    let app = app.clone();
    std::thread::Builder::new()
        .name("scan".into())
        .spawn(move || run(&app))
        .map(drop)
        .unwrap_or_else(|error| log::write(&format!("The scan couldn't start: {error}")));
}

fn run(app: &AppHandle) {
    let scanner = app.state::<Scanner>();
    let database = app.state::<Database>();
    let steam_folder = database
        .with(|store| store.setting(STEAM_FOLDER))
        .ok()
        .flatten()
        .map(PathBuf::from);
    let now = crate::now();
    let mut statuses = Vec::new();

    for (index, source) in Source::SCANNED.into_iter().enumerate() {
        scanner.set_progress(
            app,
            Some(Progress {
                done: index,
                total: STEPS,
                current: Some(source),
                previous: index.checked_sub(1).map(|i| Source::SCANNED[i]),
            }),
        );
        let scan = detect::scan(source, steam_folder.as_deref());
        for problem in &scan.problems {
            log::write(problem);
        }
        let state = match scan.outcome {
            // The store's games stay as they were: if it was uninstalled,
            // they show as "store not found".
            Outcome::NotInstalled => State::NotInstalled,
            Outcome::Found {
                games,
                launcher_missing,
            } => {
                if let Err(error) = database.with(|store| store.sync_source(source, &games, now)) {
                    log::write(&format!(
                        "{} games couldn't be saved: {error}",
                        source.name()
                    ));
                }
                if launcher_missing {
                    State::LauncherMissing
                } else {
                    State::Found
                }
            }
        };
        statuses.push(Status { source, state });
    }

    scanner.set_progress(
        app,
        Some(Progress {
            done: Source::SCANNED.len(),
            total: STEPS,
            current: Some(Source::Custom),
            previous: Source::SCANNED.last().copied(),
        }),
    );
    let finished = database.with(|store| {
        store.check_added_games()?;
        store.set_setting(SCANNED_AT, &now.to_string())?;
        store.set_flag(SCANNED_ONCE, true)
    });
    if let Err(error) = finished {
        log::write(&format!("The scan couldn't finish: {error}"));
    }

    scanner.lock().statuses = statuses;
    scanner.set_progress(app, None);
    let _ = app.emit("library-changed", ());
    Signal::send(LIBRARY_CHANGED);
    details::request_rest(app);
}
