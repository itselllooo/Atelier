//! Counting playtime.
//!
//! Windows wakes the helper when a window comes to the front. If its program
//! belongs to a game, a session starts, whoever started the game. The session
//! ends when the last of the game's programs does, or when none of them has a
//! window anymore, for launchers that stay behind in the tray.
//!
//! Only while a game runs does the helper also wake once a minute, to save the
//! session. A power cut then costs a minute or two, not the whole evening.

use std::path::PathBuf;
use std::time::Duration;

use atelier_core::instance::{PLAYED, Signal};
use atelier_core::playtime::{self, COUNT_PLAYTIME, Session, Watched};
use atelier_core::store::{Store, StoreError};
use atelier_core::{log, paths, processes};
use windows_sys::Win32::Foundation::{HANDLE, WAIT_FAILED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::INFINITE;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, QS_ALLINPUT,
};

use crate::clock::{Moment, Passed};
use crate::windows::{ForegroundEvents, Program, with_windows};

const SAVE_EVERY: Duration = Duration::from_secs(60);
/// Windows waits for at most 63 things at once, and two are the signals.
const MOST_PROGRAMS: usize = 60;

enum Library {
    Games(Vec<Watched>),
    /// The user doesn't want playtime counted.
    Off,
    Unreadable,
}

struct Playing {
    game: Watched,
    session: Session,
    programs: Vec<Program>,
    /// Up to when the session has been counted.
    counted: Moment,
    /// Whether the store was counting too, the last time it was asked. At the
    /// end it's too late to ask.
    store_counts: Option<bool>,
}

impl Playing {
    /// Adds the time since the last call to the session, and saves it.
    fn count(&mut self, store: &Store, now: Moment) -> Result<(), StoreError> {
        let store_counts = self
            .store_counts
            .unwrap_or_else(|| playtime::store_is_counting(self.game.source, &self.game.source_id));
        let passed = now.since(self.counted);
        self.counted = now;
        match passed {
            Passed::Awake(time) => {
                self.session.add(time, store_counts);
                store.save_session(&mut self.session, now.at)
            }
            Passed::Slept { played, until } => {
                self.session.add(played, store_counts);
                store.save_session(&mut self.session, until)?;
                self.session = store.begin_session(self.game.id, now.at)?;
                Ok(())
            }
        }
    }
}

/// Runs until told to stop, or until the user turns counting off.
pub fn run(stop: &Signal, changed: &Signal) {
    let Some(events) = ForegroundEvents::listen() else {
        log::write("Playtime isn't counted: Windows doesn't say which window is in front");
        return;
    };
    let Library::Games(mut games) = load() else {
        return;
    };
    let mut playing: Vec<Playing> = Vec::new();
    // Games that were already running.
    notice(&games, &mut playing, with_windows());
    let mut saved = Moment::now();

    loop {
        let mut waiting: Vec<HANDLE> = vec![stop.handle(), changed.handle()];
        waiting.extend(
            playing
                .iter()
                .flat_map(|playing| &playing.programs)
                .filter_map(Program::waitable)
                .take(MOST_PROGRAMS),
        );
        let timeout = if playing.is_empty() {
            INFINITE
        } else {
            let left = SAVE_EVERY.saturating_sub(Moment::now().awake_since(saved));
            left.as_millis() as u32
        };
        // SAFETY: the handles stay open during the call: `stop`, `changed` and
        // `playing` own them.
        let woken = unsafe {
            MsgWaitForMultipleObjectsEx(
                waiting.len() as u32,
                waiting.as_ptr(),
                timeout,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            )
        };
        if woken == WAIT_FAILED {
            log::write("Playtime isn't counted anymore: waiting for games failed");
            break;
        }
        if woken == WAIT_OBJECT_0 {
            break;
        }

        end_finished(&mut playing);
        if woken == WAIT_OBJECT_0 + 1 {
            match load() {
                Library::Games(now) => games = now,
                Library::Off => break,
                // Better the list from before than nothing.
                Library::Unreadable => {}
            }
            notice(&games, &mut playing, with_windows());
        }
        notice(&games, &mut playing, events.take());

        let now = Moment::now();
        if playing.is_empty() {
            saved = now;
        } else if now.awake_since(saved) >= SAVE_EVERY {
            saved = now;
            save(&mut playing, now);
        }
    }

    let now = Moment::now();
    if !playing.is_empty() {
        with_store(|store| {
            playing
                .iter_mut()
                .try_for_each(|playing| playing.count(store, now))
        });
        Signal::send(PLAYED);
    }
}

/// The games to look for.
fn load() -> Library {
    with_store(|store| {
        if store.flag(COUNT_PLAYTIME, true)? {
            store.watched_games().map(Library::Games)
        } else {
            Ok(Library::Off)
        }
    })
    .unwrap_or(Library::Unreadable)
}

/// Starts or continues a session for each of these processes that's a game.
fn notice(games: &[Watched], playing: &mut Vec<Playing>, processes: Vec<u32>) {
    for id in processes {
        let known = playing
            .iter()
            .flat_map(|playing| &playing.programs)
            .any(|program| program.id == id);
        if known {
            continue;
        }
        let Some(path) = processes::program_path(id) else {
            continue;
        };
        let Some(game) = playtime::game_of(games, &path) else {
            continue;
        };
        let Some(program) = Program::open(id) else {
            continue;
        };
        if let Some(already) = playing.iter_mut().find(|p| p.game.id == game.id) {
            already.programs.push(program);
            continue;
        }
        let counted = Moment::now();
        if let Some(session) = with_store(|store| store.begin_session(game.id, counted.at)) {
            playing.push(Playing {
                game: game.clone(),
                session,
                programs: vec![program],
                counted,
                store_counts: None,
            });
            Signal::send(PLAYED);
        }
    }
}

/// Ends the sessions of games whose programs have all ended.
fn end_finished(playing: &mut Vec<Playing>) {
    for playing in playing.iter_mut() {
        playing.programs.retain(|program| !program.has_ended());
    }
    end(playing, |playing| playing.programs.is_empty());
}

/// The minute's work: counts, saves, and ends games that only stayed behind
/// without a window.
fn save(playing: &mut Vec<Playing>, now: Moment) {
    for playing in playing.iter_mut() {
        playing.store_counts = Some(playtime::store_is_counting(
            playing.game.source,
            &playing.game.source_id,
        ));
    }
    let windows = with_windows();
    end(playing, |playing| {
        !playing
            .programs
            .iter()
            .any(|program| windows.contains(&program.id))
    });
    if !playing.is_empty() {
        with_store(|store| {
            playing
                .iter_mut()
                .try_for_each(|playing| playing.count(store, now))
        });
    }
}

fn end(playing: &mut Vec<Playing>, over: impl Fn(&Playing) -> bool) {
    let mut ended: Vec<Playing> = playing.extract_if(.., |playing| over(playing)).collect();
    if ended.is_empty() {
        return;
    }
    let now = Moment::now();
    with_store(|store| {
        ended
            .iter_mut()
            .try_for_each(|ended| ended.count(store, now))
    });
    Signal::send(PLAYED);
}

/// Opens the database only for as long as it's needed: idle, the helper holds
/// neither the memory nor the file. Closing it also makes sure what was saved
/// is really on the disk.
fn with_store<T>(work: impl FnOnce(&Store) -> Result<T, StoreError>) -> Option<T> {
    let result = paths::database_file()
        .ok_or(StoreError::NoDataFolder)
        .and_then(|file: PathBuf| Store::open(&file))
        .and_then(|store| work(&store));
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            log::write(&format!("Playtime couldn't be saved or read: {error}"));
            None
        }
    }
}
