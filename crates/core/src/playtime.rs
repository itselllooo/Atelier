//! Play sessions: which game a running program belongs to, what the helper
//! saves while a game runs, and the numbers a game's page shows.
//!
//! Steam and Epic count hours themselves. So nothing is counted twice, each
//! session remembers the store's total when it began and how much of it the
//! store wasn't counting. A game's total is then the larger of
//!
//! - the store's number now, and
//! - the number it had when the session began, plus what it counted since,
//!   for the time until the store updates its number,
//!
//! plus everything the store never counted.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::detect::is_address;
use crate::detect::registry::{self, Root};
use crate::processes::{self, folder_prefix};
use crate::source::Source;
use crate::store::{Store, StoreError};

/// The switch in Settings. On unless the user turns it off.
pub const COUNT_PLAYTIME: &str = "count_playtime";

/// Anything shorter is a game that closed right away, or a loading window.
const SHORTEST: Duration = Duration::from_secs(60);

/// Minutes, for a query on `games`. NULL when there are none.
pub(crate) const TOTAL_MINUTES: &str = "NULLIF(
     MAX(COALESCE(playtime_minutes, 0),
         COALESCE((SELECT COALESCE(store_minutes, 0) + SUM(seconds - uncounted_seconds) / 60
                   FROM sessions WHERE game_id = games.id
                   GROUP BY COALESCE(store_minutes, 0) ORDER BY 1 DESC LIMIT 1), 0))
     + COALESCE((SELECT SUM(uncounted_seconds) / 60 FROM sessions WHERE game_id = games.id), 0),
     0)";

/// Programs that come with games and can show a window, but aren't the game.
const NOT_THE_GAME: &[&str] = &["crash", "unins", "redist", "setup", "prereq"];

/// An installed game, with what's needed to recognize its programs.
#[derive(Debug, Clone, PartialEq)]
pub struct Watched {
    pub id: i64,
    pub source: Source,
    pub source_id: String,
    /// Lowercase. Only for games that start as a program.
    program: Option<String>,
    /// Lowercase, ending in a backslash.
    folders: Vec<String>,
}

impl Watched {
    /// How well a program fits: the longer, the better. `None` if it isn't
    /// one of this game's.
    fn fit(&self, program: &str) -> Option<usize> {
        if self.program.as_deref() == Some(program) {
            return Some(usize::MAX);
        }
        let name = program.rsplit('\\').next().unwrap_or(program);
        if NOT_THE_GAME.iter().any(|other| name.contains(other)) {
            return None;
        }
        self.folders
            .iter()
            .filter(|folder| program.starts_with(folder.as_str()))
            .map(String::len)
            .max()
    }
}

/// The game a running program belongs to. If several fit equally well, like
/// two games started by the same emulator, the first one in the list.
pub fn game_of<'a>(games: &'a [Watched], program: &str) -> Option<&'a Watched> {
    let program = program.to_lowercase();
    let mut best: Option<(usize, &Watched)> = None;
    for game in games {
        if let Some(fit) = game.fit(&program)
            && best.is_none_or(|(known, _)| fit > known)
        {
            best = Some((fit, game));
        }
    }
    best.map(|(_, game)| game)
}

/// The folder of a game the user added, if everything in it can be taken for
/// that game. A program on the desktop or in Downloads doesn't own its folder.
fn own_folder(program: &Path, shared: &[String]) -> Option<PathBuf> {
    let folder = program.parent()?;
    // A drive's root has no parent.
    folder.parent()?;
    let prefix = folder_prefix(folder);
    let is_shared = shared.iter().any(|other| other.starts_with(&prefix));
    (!is_shared).then(|| folder.to_path_buf())
}

/// Folders where unrelated programs sit next to each other.
fn shared_folders() -> Vec<String> {
    const FOLDERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";
    const DOWNLOADS: &str = "{374DE290-123F-4565-9164-39C4925E467B}";
    let known = ["Desktop", "Personal", DOWNLOADS]
        .into_iter()
        .filter_map(|name| registry::text(Root::CurrentUser, FOLDERS, Some(name)));
    let usual = [
        "USERPROFILE",
        "PUBLIC",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "ProgramData",
        "LOCALAPPDATA",
        "APPDATA",
    ]
    .into_iter()
    .filter_map(|name| std::env::var(name).ok());
    let windows = std::env::var("SystemRoot")
        .ok()
        .into_iter()
        .flat_map(|dir| [format!(r"{dir}\System32"), format!(r"{dir}\SysWOW64")]);
    known
        .chain(usual)
        .chain(windows)
        .filter(|folder| !folder.is_empty())
        .map(|folder| folder_prefix(Path::new(&folder)))
        .collect()
}

/// A folder as Windows names it for running programs. Libraries moved with a
/// link are found under both names.
fn folder_names(folder: &Path) -> Vec<String> {
    let mut names = vec![folder_prefix(folder)];
    if let Ok(real) = std::fs::canonicalize(folder) {
        let real = real.display().to_string();
        let real = match real.strip_prefix(r"\\?\UNC\") {
            Some(share) => format!(r"\\{share}"),
            None => real.strip_prefix(r"\\?\").unwrap_or(&real).to_owned(),
        };
        let real = folder_prefix(Path::new(&real));
        if !names.contains(&real) {
            names.push(real);
        }
    }
    names
}

/// Whether the store is counting this game's hours right now, by itself.
pub fn store_is_counting(source: Source, source_id: &str) -> bool {
    const STEAM: &str = r"Software\Valve\Steam";
    match source {
        // Steam says which games it sees running. If it closed meanwhile,
        // that can be out of date, so Steam has to be running too.
        Source::Steam => {
            let game = format!(r"{STEAM}\Apps\{source_id}");
            let steam = format!(r"{STEAM}\ActiveProcess");
            registry::number(Root::CurrentUser, &game, "Running") == Some(1)
                && registry::number(Root::CurrentUser, &steam, "pid")
                    .and_then(processes::program_path)
                    .is_some_and(|program| program.to_lowercase().ends_with(r"\steam.exe"))
        }
        // Epic's launcher also counts games it didn't start.
        Source::Epic => processes::running()
            .iter()
            .any(|process| process.name.eq_ignore_ascii_case("EpicGamesLauncher.exe")),
        Source::Gog | Source::Xbox | Source::Custom => false,
    }
}

/// Adds a session (start, end, seconds played) to the stretches between
/// `edges` that it touches, by time.
pub(crate) fn share_out(
    (start, end, seconds): (i64, i64, i64),
    edges: &[i64],
    stretches: &mut [i64],
) {
    let length = (end - start).max(1);
    for (stretch, edge) in stretches.iter_mut().zip(edges.windows(2)) {
        let inside = (end.min(edge[1]) - start.max(edge[0])).max(0);
        *stretch += seconds * inside / length;
    }
}

/// One stretch of playing, from the game's window opening to it closing, or to
/// the PC going to sleep.
#[derive(Debug)]
pub struct Session {
    /// `None` until it's long enough to keep.
    row: Option<i64>,
    pub game: i64,
    started_at: i64,
    played: Duration,
    uncounted: Duration,
    /// The store's total when this began.
    store_minutes: Option<u32>,
}

impl Session {
    pub fn add(&mut self, time: Duration, store_counts: bool) {
        self.played += time;
        if !store_counts {
            self.uncounted += time;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastSession {
    pub ended_at: i64,
    pub seconds: i64,
}

/// What a game's page shows about when it was played.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayHistory {
    /// Seconds played in each stretch asked for.
    pub weeks: Vec<i64>,
    pub last: Option<LastSession>,
}

impl Store {
    /// Every installed game, most recently played first. Things like OBS
    /// Studio are left out unless the user chose to show them.
    pub fn watched_games(&self) -> Result<Vec<Watched>, StoreError> {
        let shared = shared_folders();
        let mut select = self.connection.prepare(
            "SELECT id, store, store_id, install_dir, launch_target FROM games
             WHERE installed = 1 AND NOT (not_a_game = 1 AND hidden IS NULL)
             ORDER BY COALESCE(last_played_at, 0) DESC, id",
        )?;
        let mut rows = select.query([])?;
        let mut games = Vec::new();
        while let Some(row) = rows.next()? {
            let Some(source) = Source::parse(&row.get::<_, String>(1)?) else {
                continue;
            };
            let install_dir: Option<String> = row.get(3)?;
            let target: String = row.get(4)?;
            let program = (!is_address(&target)).then(|| PathBuf::from(target));
            let folder = install_dir.map(PathBuf::from).or_else(|| {
                program
                    .as_deref()
                    .and_then(|program| own_folder(program, &shared))
            });
            games.push(Watched {
                id: row.get(0)?,
                source,
                source_id: row.get(2)?,
                program: program.map(|program| program.display().to_string().to_lowercase()),
                folders: folder.as_deref().map(folder_names).unwrap_or_default(),
            });
        }
        Ok(games)
    }

    /// Notes that a game is being played. Nothing else is saved until the
    /// session is worth keeping.
    pub fn begin_session(&self, game: i64, now: i64) -> Result<Session, StoreError> {
        self.mark_played(game, now)?;
        let store_minutes = self
            .connection
            .query_row(
                "SELECT playtime_minutes FROM games WHERE id = ?1",
                [game],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        Ok(Session {
            row: None,
            game,
            started_at: now,
            played: Duration::ZERO,
            uncounted: Duration::ZERO,
            store_minutes,
        })
    }

    /// Saves a session so far. Called every minute, so a power cut loses very
    /// little.
    pub fn save_session(&self, session: &mut Session, now: i64) -> Result<(), StoreError> {
        if session.played < SHORTEST {
            return Ok(());
        }
        let played = session.played.as_secs() as i64;
        let uncounted = session.uncounted.as_secs() as i64;
        let transaction = self.connection.unchecked_transaction()?;
        match session.row {
            Some(row) => {
                transaction.execute(
                    "UPDATE sessions SET ended_at = ?2, seconds = ?3, uncounted_seconds = ?4
                     WHERE id = ?1",
                    params![row, now, played, uncounted],
                )?;
            }
            None => {
                // Nothing is added for a game removed in the meantime.
                let added = transaction.execute(
                    "INSERT INTO sessions
                         (game_id, started_at, ended_at, seconds, uncounted_seconds, store_minutes)
                     SELECT id, ?2, ?3, ?4, ?5, ?6 FROM games WHERE id = ?1",
                    params![
                        session.game,
                        session.started_at,
                        now,
                        played,
                        uncounted,
                        session.store_minutes
                    ],
                )?;
                session.row = (added > 0).then(|| transaction.last_insert_rowid());
            }
        }
        transaction.execute(
            "UPDATE games SET last_played_at = MAX(COALESCE(last_played_at, 0), ?2) WHERE id = ?1",
            [session.game, now],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// How long a game was played between each pair of moments in `edges`, and
    /// its last session. A session that crosses an edge is shared out by time.
    pub fn play_history(&self, id: i64, edges: &[i64]) -> Result<PlayHistory, StoreError> {
        let mut weeks = vec![0; edges.len().saturating_sub(1)];
        if let (Some(&first), Some(&end)) = (edges.first(), edges.last()) {
            let mut select = self.connection.prepare(
                "SELECT started_at, ended_at, seconds FROM sessions
                 WHERE game_id = ?1 AND ended_at > ?2 AND started_at < ?3",
            )?;
            let mut rows = select.query([id, first, end])?;
            while let Some(row) = rows.next()? {
                share_out((row.get(0)?, row.get(1)?, row.get(2)?), edges, &mut weeks);
            }
        }
        let last = self
            .connection
            .query_row(
                "SELECT ended_at, seconds FROM sessions WHERE game_id = ?1
                 ORDER BY started_at DESC LIMIT 1",
                [id],
                |row| {
                    Ok(LastSession {
                        ended_at: row.get(0)?,
                        seconds: row.get(1)?,
                    })
                },
            )
            .optional()?;
        Ok(PlayHistory { weeks, last })
    }

    /// When a game was played, to tell which screenshots are its own.
    pub fn play_times(&self, id: i64) -> Result<Vec<(i64, i64)>, StoreError> {
        let mut select = self
            .connection
            .prepare("SELECT started_at, ended_at FROM sessions WHERE game_id = ?1")?;
        let times = select
            .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(times)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{Art, FoundGame, Launch};
    use crate::library::{CoverChoice, NewGame, Query, Sort};

    const MINUTE: Duration = Duration::from_secs(60);

    fn watched(id: i64, program: Option<&str>, folders: &[&str]) -> Watched {
        Watched {
            id,
            source: Source::Custom,
            source_id: id.to_string(),
            program: program.map(str::to_lowercase),
            folders: folders
                .iter()
                .map(|folder| folder_prefix(Path::new(folder)))
                .collect(),
        }
    }

    fn found(id: &str, minutes: Option<u32>) -> FoundGame {
        FoundGame {
            source: Source::Steam,
            source_id: id.into(),
            title: format!("Lanterns {id}"),
            install_dir: Some(PathBuf::from(format!(r"C:\Games\Lanterns {id}"))),
            launch: Launch::address(format!("steam://rungameid/{id}")),
            last_played: None,
            playtime_minutes: minutes,
            size_bytes: None,
            achievements: None,
            art: Art::default(),
        }
    }

    fn sync(store: &Store, minutes: Option<u32>) {
        store
            .sync_source(Source::Steam, &[found("7", minutes)], 0)
            .unwrap();
    }

    fn total(store: &Store) -> Option<u32> {
        store.page(&Query::default(), 0, 1).unwrap()[0].playtime_minutes
    }

    fn play(store: &Store, game: i64, start: i64, minutes: u32, store_counts: bool) {
        let mut session = store.begin_session(game, start).unwrap();
        for minute in 1..=minutes {
            session.add(MINUTE, store_counts);
            store
                .save_session(&mut session, start + 60 * i64::from(minute))
                .unwrap();
        }
    }

    #[test]
    fn finds_the_game_a_program_belongs_to() {
        let games = [
            watched(1, None, &[r"C:\Games\Hades"]),
            watched(2, None, &[r"C:\Games\Hades II"]),
            watched(3, None, &[r"C:\Games\Hades\Mods\Tidewater"]),
            watched(4, Some(r"D:\Emulator\emu.exe"), &[]),
            watched(5, Some(r"D:\Emulator\emu.exe"), &[]),
        ];
        let id = |program: &str| game_of(&games, program).map(|game| game.id);
        assert_eq!(id(r"C:\Games\HADES\x64\Hades.exe"), Some(1));
        assert_eq!(id(r"C:\Games\Hades II\Hades2.exe"), Some(2));
        assert_eq!(
            id(r"C:\Games\Hades\Mods\Tidewater\tide.exe"),
            Some(3),
            "the closest folder wins"
        );
        assert_eq!(id(r"D:\Emulator\emu.exe"), Some(4), "the most recent wins");
        assert_eq!(id(r"D:\Emulator\other.exe"), None);
        assert_eq!(id(r"C:\Games\Hades\CrashReportClient.exe"), None);
        assert_eq!(id(r"C:\Windows\explorer.exe"), None);
    }

    #[test]
    fn a_program_on_the_desktop_does_not_own_the_desktop() {
        let shared = [
            folder_prefix(Path::new(r"C:\Users\ana\Desktop")),
            folder_prefix(Path::new(r"C:\Program Files")),
        ];
        let own = |program: &str| own_folder(Path::new(program), &shared);
        assert_eq!(own(r"C:\Users\ana\Desktop\game.exe"), None);
        assert_eq!(own(r"C:\Users\game.exe"), None, "it holds the desktop");
        assert_eq!(own(r"C:\Program Files\game.exe"), None);
        assert_eq!(own(r"D:\game.exe"), None);
        assert_eq!(
            own(r"C:\Program Files\Tidewater\game.exe"),
            Some(PathBuf::from(r"C:\Program Files\Tidewater"))
        );
        assert!(shared_folders().len() > 5, "this PC has them too");
    }

    #[test]
    fn hours_the_store_counts_are_never_added_twice() {
        let store = Store::in_memory().unwrap();
        sync(&store, Some(100));
        play(&store, 1, 1_000, 30, true);
        assert_eq!(total(&store), Some(130), "Steam hasn't updated yet");
        sync(&store, Some(130));
        assert_eq!(total(&store), Some(130), "now it has");
        sync(&store, Some(200));
        assert_eq!(total(&store), Some(200), "played on another PC");
    }

    #[test]
    fn hours_the_store_missed_are_added() {
        let store = Store::in_memory().unwrap();
        sync(&store, Some(100));
        play(&store, 1, 1_000, 20, false);
        assert_eq!(total(&store), Some(120));
        play(&store, 1, 9_000, 10, true);
        assert_eq!(total(&store), Some(130), "Steam hasn't updated yet");
        sync(&store, Some(110));
        assert_eq!(total(&store), Some(130));
    }

    #[test]
    fn two_sessions_before_the_store_updates_both_count() {
        let store = Store::in_memory().unwrap();
        sync(&store, Some(100));
        play(&store, 1, 1_000, 30, true);
        play(&store, 1, 9_000, 15, true);
        assert_eq!(total(&store), Some(145));
        sync(&store, Some(145));
        assert_eq!(total(&store), Some(145));
    }

    #[test]
    fn games_no_store_counts_use_the_sessions_alone() {
        let store = Store::in_memory().unwrap();
        sync(&store, None);
        assert_eq!(total(&store), None);
        play(&store, 1, 1_000, 45, false);
        play(&store, 1, 9_000, 45, false);
        assert_eq!(total(&store), Some(90));
        let game = store.game(1).unwrap().unwrap();
        assert_eq!(game.row.playtime_minutes, Some(90));
        assert_eq!(game.row.last_played_at, Some(9_000 + 45 * 60));
    }

    #[test]
    fn sorting_by_playtime_uses_the_total() {
        let store = Store::in_memory().unwrap();
        store
            .sync_source(
                Source::Steam,
                &[found("7", Some(50)), found("8", None), found("9", Some(10))],
                0,
            )
            .unwrap();
        play(&store, 2, 1_000, 60, false);
        let query = Query {
            sort: Sort::Playtime,
            ..Query::default()
        };
        let ids: Vec<i64> = store
            .page(&query, 0, 9)
            .unwrap()
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(ids, [2, 1, 3]);
    }

    #[test]
    fn a_game_that_closes_right_away_leaves_no_session() {
        let store = Store::in_memory().unwrap();
        sync(&store, None);
        let mut session = store.begin_session(1, 1_000).unwrap();
        session.add(Duration::from_secs(40), false);
        store.save_session(&mut session, 1_040).unwrap();
        assert_eq!(store.play_history(1, &[]).unwrap().last, None);
        assert_eq!(
            store.game(1).unwrap().unwrap().row.last_played_at,
            Some(1_000),
            "it still counts as opened"
        );
    }

    #[test]
    fn a_game_removed_while_it_runs_is_left_alone() {
        let store = Store::in_memory().unwrap();
        let id = store
            .add_game(
                &NewGame {
                    title: "Tidewater".into(),
                    target: r"C:\Games\Tidewater\tidewater.exe".into(),
                    args: None,
                    working_dir: None,
                    cover: CoverChoice::Auto,
                    picture: None,
                },
                0,
            )
            .unwrap();
        play(&store, id, 1_000, 5, false);
        let mut session = store.begin_session(id, 5_000).unwrap();
        store.remove_added(id).unwrap();
        session.add(MINUTE * 2, false);
        store.save_session(&mut session, 5_120).unwrap();
        let left: i64 = store
            .connection
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0, "its history goes with it");
    }

    #[test]
    fn weeks_share_a_session_that_crosses_them() {
        let store = Store::in_memory().unwrap();
        sync(&store, None);
        // Ten minutes: six before the edge at 1,000 and four after.
        play(&store, 1, 640, 10, false);
        let history = store.play_history(1, &[0, 1_000, 2_000, 3_000]).unwrap();
        assert_eq!(history.weeks, [360, 240, 0]);
        assert_eq!(
            history.last,
            Some(LastSession {
                ended_at: 1_240,
                seconds: 600
            })
        );
        assert_eq!(store.play_times(1).unwrap(), [(640, 1_240)]);
        assert!(store.play_history(1, &[]).unwrap().weeks.is_empty());
    }

    #[test]
    fn software_is_not_watched_until_the_user_shows_it() {
        let store = Store::in_memory().unwrap();
        sync(&store, None);
        assert_eq!(store.watched_games().unwrap().len(), 1);
        store
            .connection
            .execute("UPDATE games SET not_a_game = 1", [])
            .unwrap();
        assert_eq!(store.watched_games().unwrap(), []);
        store.set_hidden(1, false).unwrap();
        let games = store.watched_games().unwrap();
        assert_eq!(
            game_of(&games, r"c:\games\lanterns 7\bin\lanterns.exe").map(|game| game.id),
            Some(1)
        );
    }
}
