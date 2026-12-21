//! The local SQLite database.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};

use crate::theme::Theme;

const THEME_KEY: &str = "theme";

/// Each entry upgrades the database by one version. Never edit an entry that
/// has shipped: add a new one instead.
const MIGRATIONS: &[&str] = &[
    // 1: settings and games
    "CREATE TABLE settings (
         key   TEXT PRIMARY KEY,
         value TEXT NOT NULL
     ) STRICT, WITHOUT ROWID;

     CREATE TABLE games (
         id             INTEGER PRIMARY KEY,
         store          TEXT NOT NULL
                        CHECK (store IN ('steam', 'epic', 'gog', 'xbox', 'custom')),
         store_id       TEXT NOT NULL,
         title          TEXT NOT NULL,
         install_dir    TEXT,
         launch_target  TEXT NOT NULL,
         added_at       INTEGER NOT NULL,
         last_played_at INTEGER,
         UNIQUE (store, store_id)
     ) STRICT;

     CREATE INDEX games_by_last_played ON games (last_played_at DESC);",
    // 2: what the library page shows and how games start. added_at is when
    // Atelier first found a game, or 0 for games already installed at the
    // first scan, so "Last played" doesn't put them all on top.
    "ALTER TABLE games ADD COLUMN sort_title TEXT NOT NULL DEFAULT '';
     ALTER TABLE games ADD COLUMN launch_args TEXT;
     ALTER TABLE games ADD COLUMN working_dir TEXT;
     ALTER TABLE games ADD COLUMN installed INTEGER NOT NULL DEFAULT 1;
     ALTER TABLE games ADD COLUMN playtime_minutes INTEGER;
     ALTER TABLE games ADD COLUMN size_bytes INTEGER;
     ALTER TABLE games ADD COLUMN cover_source TEXT;
     ALTER TABLE games ADD COLUMN wide_source TEXT;
     UPDATE games SET sort_title = lower(title);
     CREATE INDEX games_by_title ON games (sort_title);",
    // 3: the game page. What the user changes (custom_*, cover_choice, hidden,
    // favorite, direct_start) is kept apart from what a scan writes, so a scan
    // never undoes it. hidden is NULL until the user decides: then not_a_game
    // does.
    "ALTER TABLE games ADD COLUMN custom_title TEXT;
     ALTER TABLE games ADD COLUMN cover_choice TEXT NOT NULL DEFAULT 'auto'
         CHECK (cover_choice IN ('auto', 'plain', 'picture'));
     ALTER TABLE games ADD COLUMN custom_cover TEXT;
     ALTER TABLE games ADD COLUMN hero_source TEXT;
     ALTER TABLE games ADD COLUMN logo_source TEXT;
     ALTER TABLE games ADD COLUMN fetched_cover TEXT;
     ALTER TABLE games ADD COLUMN fetched_wide TEXT;
     ALTER TABLE games ADD COLUMN fetched_hero TEXT;
     ALTER TABLE games ADD COLUMN hidden INTEGER;
     ALTER TABLE games ADD COLUMN not_a_game INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE games ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE games ADD COLUMN achievements_done INTEGER;
     ALTER TABLE games ADD COLUMN achievements_total INTEGER;
     ALTER TABLE games ADD COLUMN direct_start INTEGER NOT NULL DEFAULT 0;
     UPDATE games SET custom_cover = cover_source, cover_choice = 'picture', cover_source = NULL
         WHERE store = 'custom' AND cover_source IS NOT NULL;
     CREATE TABLE metadata (
         game_id    INTEGER PRIMARY KEY REFERENCES games (id) ON DELETE CASCADE,
         fetched_at INTEGER NOT NULL,
         details    TEXT,
         reviews    TEXT
     ) STRICT;",
    // 4: play sessions. store_minutes is the store's own total when the
    // session began, and uncounted_seconds the part the store didn't see.
    // Together they keep hours from being counted twice (see playtime.rs).
    "CREATE TABLE sessions (
         id                INTEGER PRIMARY KEY,
         game_id           INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
         started_at        INTEGER NOT NULL,
         ended_at          INTEGER NOT NULL,
         seconds           INTEGER NOT NULL,
         uncounted_seconds INTEGER NOT NULL,
         store_minutes     INTEGER
     ) STRICT;
     CREATE INDEX sessions_by_game ON sessions (game_id, started_at);",
];

#[derive(Debug)]
pub enum StoreError {
    /// `%LOCALAPPDATA%` isn't set, so there is nowhere to put the file.
    NoDataFolder,
    /// The data folder couldn't be created.
    Folder(std::io::Error),
    /// The file was written by a newer version of Atelier.
    Newer {
        found: u32,
        supported: u32,
    },
    Sqlite(rusqlite::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::NoDataFolder => write!(f, "Windows didn't give a local app data folder"),
            StoreError::Folder(error) => write!(f, "the data folder can't be created: {error}"),
            StoreError::Newer { found, supported } => write!(
                f,
                "the database is from a newer version of Atelier \
                 (version {found}, this one reads up to {supported})"
            ),
            StoreError::Sqlite(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        StoreError::Sqlite(error)
    }
}

pub struct Store {
    pub(crate) connection: Connection,
}

impl Store {
    /// Opens the database, creating the folder and the file if needed, and
    /// brings it up to the current version.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(StoreError::Folder)?;
        }
        Self::prepare(Connection::open(path)?)
    }

    fn prepare(mut connection: Connection) -> Result<Self, StoreError> {
        // The launcher and the helper both use this file: WAL lets one read
        // while the other writes, and the timeout covers two writes at once.
        connection.busy_timeout(Duration::from_secs(3))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        // Negative means KiB. SQLite's default would be 2 MB.
        connection.pragma_update(None, "cache_size", -512)?;
        migrate(&mut connection, MIGRATIONS)?;
        Ok(Self { connection })
    }

    /// A database that only lives in memory, for tests.
    #[cfg(test)]
    pub(crate) fn in_memory() -> Result<Self, StoreError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    pub fn remove_setting(&self, key: &str) -> Result<(), StoreError> {
        self.connection
            .execute("DELETE FROM settings WHERE key = ?1", [key])?;
        Ok(())
    }

    /// A yes/no setting, or `default` if it was never changed.
    pub fn flag(&self, key: &str, default: bool) -> Result<bool, StoreError> {
        Ok(self.setting(key)?.map_or(default, |value| value == "1"))
    }

    pub fn set_flag(&self, key: &str, on: bool) -> Result<(), StoreError> {
        self.set_setting(key, if on { "1" } else { "0" })
    }

    pub fn theme(&self) -> Result<Theme, StoreError> {
        Ok(self
            .setting(THEME_KEY)?
            .map_or_else(Theme::default, |value| Theme::from_stored(&value)))
    }

    pub fn set_theme(&self, theme: Theme) -> Result<(), StoreError> {
        self.set_setting(THEME_KEY, theme.as_str())
    }
}

/// Applies the migrations the file doesn't have yet, each in its own
/// transaction: a failed upgrade leaves the previous version intact.
fn migrate(connection: &mut Connection, migrations: &[&str]) -> Result<(), StoreError> {
    let found: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let supported = migrations.len() as u32;
    if found > supported {
        return Err(StoreError::Newer { found, supported });
    }
    for (version, sql) in (1_u32..).zip(migrations).skip(found as usize) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", version)?;
        transaction.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(connection: &Connection) -> u32 {
        connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    /// A database path in its own temporary folder, removed afterwards.
    struct TempDatabase(std::path::PathBuf);

    impl TempDatabase {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("atelier-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            Self(folder)
        }

        fn file(&self) -> std::path::PathBuf {
            // Non-English folder names must work.
            self.0.join("Données ゲーム").join("atelier.db")
        }
    }

    impl Drop for TempDatabase {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_database_starts_empty_and_dark() {
        let temp = TempDatabase::new("new");
        let store = Store::open(&temp.file()).unwrap();
        assert_eq!(store.theme().unwrap(), Theme::Dark);
        assert_eq!(version(&store.connection), MIGRATIONS.len() as u32);
    }

    #[test]
    fn settings_survive_reopening() {
        let temp = TempDatabase::new("reopen");
        Store::open(&temp.file())
            .unwrap()
            .set_theme(Theme::Light)
            .unwrap();
        let store = Store::open(&temp.file()).unwrap();
        assert_eq!(store.theme().unwrap(), Theme::Light);
        store.set_theme(Theme::System).unwrap();
        assert_eq!(store.theme().unwrap(), Theme::System);
    }

    #[test]
    fn the_launcher_and_helper_can_open_it_together() {
        let temp = TempDatabase::new("shared");
        let launcher = Store::open(&temp.file()).unwrap();
        let helper = Store::open(&temp.file()).unwrap();
        launcher.set_theme(Theme::Light).unwrap();
        assert_eq!(helper.theme().unwrap(), Theme::Light);
    }

    #[test]
    fn flags_have_defaults_until_changed() {
        let temp = TempDatabase::new("flags");
        let store = Store::open(&temp.file()).unwrap();
        assert!(store.flag("scan_on_start", true).unwrap());
        store.set_flag("scan_on_start", false).unwrap();
        assert!(!store.flag("scan_on_start", true).unwrap());
    }

    #[test]
    fn a_version_1_database_is_upgraded_and_keeps_its_games() {
        let temp = TempDatabase::new("upgrade");
        std::fs::create_dir_all(temp.file().parent().unwrap()).unwrap();
        let mut connection = Connection::open(temp.file()).unwrap();
        migrate(&mut connection, &MIGRATIONS[..1]).unwrap();
        connection
            .execute(
                "INSERT INTO games (store, store_id, title, launch_target, added_at)
                 VALUES ('custom', 'a', 'Éclair Rush', 'a.exe', 5)",
                [],
            )
            .unwrap();
        drop(connection);
        let store = Store::open(&temp.file()).unwrap();
        let (sort_title, installed): (String, bool) = store
            .connection
            .query_row("SELECT sort_title, installed FROM games", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        // SQLite only lowercases English letters. Atelier writes this column
        // itself from now on, so that only matters for this upgrade.
        assert_eq!(sort_title, "Éclair rush");
        assert!(installed);
    }

    #[test]
    fn a_database_from_a_newer_version_is_refused() {
        let temp = TempDatabase::new("newer");
        let store = Store::open(&temp.file()).unwrap();
        store
            .connection
            .pragma_update(None, "user_version", MIGRATIONS.len() as u32 + 1)
            .unwrap();
        drop(store);
        assert!(matches!(
            Store::open(&temp.file()),
            Err(StoreError::Newer { .. })
        ));
    }

    #[test]
    fn a_file_that_is_not_a_database_is_reported_and_kept() {
        let temp = TempDatabase::new("garbage");
        std::fs::create_dir_all(temp.file().parent().unwrap()).unwrap();
        std::fs::write(temp.file(), b"this is not a database, not even close").unwrap();
        assert!(Store::open(&temp.file()).is_err());
        assert!(temp.file().exists());
    }

    #[test]
    fn a_failed_migration_rolls_back() {
        let mut connection = Connection::open_in_memory().unwrap();
        let broken = [
            "CREATE TABLE first (id INTEGER) STRICT;",
            "CREATE TABLE second (id INTEGER) STRICT; NOT SQL;",
        ];
        assert!(migrate(&mut connection, &broken).is_err());
        assert_eq!(version(&connection), 1);
        let tables: u32 = connection
            .query_row("SELECT COUNT(*) FROM sqlite_schema", [], |row| row.get(0))
            .unwrap();
        assert_eq!(tables, 1);
    }

    #[test]
    fn games_need_a_known_store_and_a_unique_id() {
        let temp = TempDatabase::new("games");
        let store = Store::open(&temp.file()).unwrap();
        let add = |shop: &str, id: &str| {
            store.connection.execute(
                "INSERT INTO games (store, store_id, title, launch_target, added_at)
                 VALUES (?1, ?2, 'Tidewater', 'tidewater.exe', 0)",
                [shop, id],
            )
        };
        add("steam", "1").unwrap();
        add("gog", "1").unwrap();
        assert!(add("steam", "1").is_err());
        assert!(add("itch", "1").is_err());
    }
}
