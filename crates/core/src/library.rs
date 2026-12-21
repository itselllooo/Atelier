//! The game library in the database: keeping it in step with the stores, and
//! the queries the library page makes. The page asks for one screenful at a
//! time, so the interface never holds the whole library.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{OptionalExtension, Row, params, params_from_iter};
use serde::{Deserialize, Serialize};

use crate::detect::{FoundGame, is_address};
use crate::source::Source;
use crate::store::{Store, StoreError};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    /// Most recent first. Games added since the first scan count as recent.
    #[default]
    LastPlayed,
    Name,
    Playtime,
    RecentlyAdded,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Query {
    pub source: Option<Source>,
    pub search: String,
    pub sort: Sort,
}

/// What a card needs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameRow {
    pub id: i64,
    pub source: Source,
    pub title: String,
    pub last_played_at: Option<i64>,
    pub playtime_minutes: Option<u32>,
    /// Changes when the artwork file changes, so the interface reloads it.
    pub cover: Option<String>,
    pub wide: Option<String>,
}

/// What starting a game needs.
#[derive(Debug, Clone, PartialEq)]
pub struct GameLaunch {
    pub id: i64,
    pub source: Source,
    pub title: String,
    pub target: String,
    pub args: Option<String>,
    pub working_dir: Option<String>,
    pub install_dir: Option<String>,
}

/// A game the user adds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGame {
    pub title: String,
    pub target: String,
    pub args: Option<String>,
    pub working_dir: Option<String>,
    pub cover: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Artwork {
    Cover,
    Wide,
}

const ROW_COLUMNS: &str =
    "id, store, title, last_played_at, playtime_minutes, cover_source, wide_source";

impl Store {
    /// Brings one store's games up to date after a scan. Games that are no
    /// longer installed stay in the database, hidden, so their history is
    /// kept if they come back.
    pub fn sync_source(
        &self,
        source: Source,
        games: &[FoundGame],
        now: i64,
    ) -> Result<(), StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let first_scan: bool = transaction.query_row(
            "SELECT NOT EXISTS (SELECT 1 FROM games WHERE store != 'custom')",
            [],
            |row| row.get(0),
        )?;
        let added_at = if first_scan { 0 } else { now };
        transaction.execute(
            "UPDATE games SET installed = 0 WHERE store = ?1",
            [source.as_str()],
        )?;
        {
            let mut upsert = transaction.prepare(
                "INSERT INTO games (store, store_id, title, sort_title, install_dir, launch_target,
                     launch_args, working_dir, added_at, last_played_at, playtime_minutes,
                     size_bytes, cover_source, wide_source, installed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 1)
                 ON CONFLICT (store, store_id) DO UPDATE SET
                     title = excluded.title,
                     sort_title = excluded.sort_title,
                     install_dir = excluded.install_dir,
                     launch_target = excluded.launch_target,
                     launch_args = excluded.launch_args,
                     working_dir = excluded.working_dir,
                     last_played_at = MAX(COALESCE(last_played_at, excluded.last_played_at),
                                          COALESCE(excluded.last_played_at, last_played_at)),
                     playtime_minutes = COALESCE(excluded.playtime_minutes, playtime_minutes),
                     size_bytes = excluded.size_bytes,
                     cover_source = excluded.cover_source,
                     wide_source = excluded.wide_source,
                     installed = 1",
            )?;
            for game in games {
                let path = |path: &Option<std::path::PathBuf>| {
                    path.as_ref().map(|path| path.display().to_string())
                };
                upsert.execute(params![
                    source.as_str(),
                    game.source_id,
                    game.title,
                    sort_title(&game.title),
                    path(&game.install_dir),
                    game.launch.target,
                    game.launch.args,
                    path(&game.launch.working_dir),
                    added_at,
                    game.last_played,
                    game.playtime_minutes,
                    game.size_bytes.map(|size| size as i64),
                    path(&game.cover),
                    path(&game.wide_art),
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Hides games the user added whose program was removed, and shows them
    /// again if it's back.
    pub fn check_added_games(&self) -> Result<(), StoreError> {
        let mut select = self
            .connection
            .prepare("SELECT id, launch_target FROM games WHERE store = 'custom'")?;
        let games: Vec<(i64, String)> = select
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (id, target) in games {
            let present = is_address(&target) || Path::new(&target).exists();
            self.connection.execute(
                "UPDATE games SET installed = ?2 WHERE id = ?1",
                params![id, present],
            )?;
        }
        Ok(())
    }

    /// How many installed games match, for the height of the grid.
    pub fn count(&self, query: &Query) -> Result<u32, StoreError> {
        let (filter, values) = filter(query);
        Ok(self.connection.query_row(
            &format!("SELECT COUNT(*) FROM games WHERE {filter}"),
            params_from_iter(values),
            |row| row.get(0),
        )?)
    }

    /// One stretch of the grid.
    pub fn page(&self, query: &Query, offset: u32, limit: u32) -> Result<Vec<GameRow>, StoreError> {
        let (filter, mut values) = filter(query);
        let order = match query.sort {
            Sort::LastPlayed => "COALESCE(last_played_at, added_at) DESC, sort_title, id",
            Sort::Name => "sort_title, id",
            Sort::Playtime => "COALESCE(playtime_minutes, 0) DESC, sort_title, id",
            Sort::RecentlyAdded => "id DESC",
        };
        values.push(Value::Integer(limit.into()));
        values.push(Value::Integer(offset.into()));
        let mut select = self.connection.prepare(&format!(
            "SELECT {ROW_COLUMNS} FROM games WHERE {filter} ORDER BY {order} LIMIT ? OFFSET ?"
        ))?;
        let rows = select
            .query_map(params_from_iter(values), game_row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Games most recently played, for the row at the top.
    pub fn recent(&self, limit: u32) -> Result<Vec<GameRow>, StoreError> {
        let mut select = self.connection.prepare(&format!(
            "SELECT {ROW_COLUMNS} FROM games
             WHERE installed = 1 AND last_played_at IS NOT NULL
             ORDER BY last_played_at DESC, id LIMIT ?1"
        ))?;
        let rows = select
            .query_map([limit], game_row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Installed games per store, for the filters.
    pub fn counts(&self) -> Result<HashMap<Source, u32>, StoreError> {
        let mut select = self
            .connection
            .prepare("SELECT store, COUNT(*) FROM games WHERE installed = 1 GROUP BY store")?;
        let counts = select
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)))?
            .filter_map(|row| {
                row.map(|(store, count)| Source::parse(&store).map(|source| (source, count)))
                    .transpose()
            })
            .collect::<Result<_, _>>()?;
        Ok(counts)
    }

    pub fn launch_info(&self, id: i64) -> Result<Option<GameLaunch>, StoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT id, store, title, launch_target, launch_args, working_dir, install_dir
                 FROM games WHERE id = ?1 AND installed = 1",
                [id],
                |row| {
                    Ok(GameLaunch {
                        id: row.get(0)?,
                        source: source_in(row, 1)?,
                        title: row.get(2)?,
                        target: row.get(3)?,
                        args: row.get(4)?,
                        working_dir: row.get(5)?,
                        install_dir: row.get(6)?,
                    })
                },
            )
            .optional()?)
    }

    /// The file a game's cover or wide picture is made from.
    pub fn artwork_source(&self, id: i64, kind: Artwork) -> Result<Option<String>, StoreError> {
        let column = match kind {
            Artwork::Cover => "cover_source",
            Artwork::Wide => "wide_source",
        };
        Ok(self
            .connection
            .query_row(
                &format!("SELECT {column} FROM games WHERE id = ?1"),
                [id],
                |row| row.get(0),
            )
            .optional()?
            .flatten())
    }

    pub fn mark_played(&self, id: i64, now: i64) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE games SET last_played_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        Ok(())
    }

    /// The id of an installed game that already starts `target`, if any.
    pub fn find_added(&self, target: &str) -> Result<Option<i64>, StoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT id FROM games
                 WHERE store = 'custom' AND store_id = ?1 AND installed = 1",
                [added_id(target)],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn add_game(&self, game: &NewGame, now: i64) -> Result<i64, StoreError> {
        let title = game.title.trim();
        self.connection.execute(
            "INSERT INTO games (store, store_id, title, sort_title, launch_target, launch_args,
                 working_dir, cover_source, added_at, installed)
             VALUES ('custom', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1)
             ON CONFLICT (store, store_id) DO UPDATE SET
                 title = excluded.title, sort_title = excluded.sort_title,
                 launch_args = excluded.launch_args, working_dir = excluded.working_dir,
                 cover_source = excluded.cover_source, added_at = excluded.added_at,
                 installed = 1",
            params![
                added_id(&game.target),
                title,
                sort_title(title),
                game.target,
                game.args.as_deref().filter(|args| !args.trim().is_empty()),
                game.working_dir,
                game.cover,
                now,
            ],
        )?;
        Ok(self.connection.query_row(
            "SELECT id FROM games WHERE store = 'custom' AND store_id = ?1",
            [added_id(&game.target)],
            |row| row.get(0),
        )?)
    }

    /// Removes a game the user added. Games from stores can't be removed here.
    pub fn remove_added(&self, id: i64) -> Result<bool, StoreError> {
        Ok(self
            .connection
            .execute("DELETE FROM games WHERE id = ?1 AND store = 'custom'", [id])?
            > 0)
    }
}

fn filter(query: &Query) -> (String, Vec<Value>) {
    let mut filter = String::from("installed = 1");
    let mut values = Vec::new();
    if let Some(source) = query.source {
        filter.push_str(" AND store = ?");
        values.push(Value::Text(source.as_str().into()));
    }
    let search = sort_title(query.search.trim());
    if !search.is_empty() {
        filter.push_str(" AND instr(sort_title, ?) > 0");
        values.push(Value::Text(search));
    }
    (filter, values)
}

fn game_row(row: &Row<'_>) -> rusqlite::Result<GameRow> {
    let key = |index| -> rusqlite::Result<Option<String>> {
        Ok(row
            .get::<_, Option<String>>(index)?
            .map(|path| artwork_key(&path)))
    };
    Ok(GameRow {
        id: row.get(0)?,
        source: source_in(row, 1)?,
        title: row.get(2)?,
        last_played_at: row.get(3)?,
        playtime_minutes: row.get(4)?,
        cover: key(5)?,
        wide: key(6)?,
    })
}

fn source_in(row: &Row<'_>, index: usize) -> rusqlite::Result<Source> {
    let text: String = row.get(index)?;
    Source::parse(&text).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            format!("unknown store {text}").into(),
        )
    })
}

/// Lowercase and without accents, for sorting and searching: "Ärger" sorts
/// with the A's, and "arger" finds it.
fn sort_title(title: &str) -> String {
    let mut folded = String::with_capacity(title.len());
    for c in title.to_lowercase().chars() {
        match fold(c) {
            Some(plain) => folded.push_str(plain),
            None => folded.push(c),
        }
    }
    folded
}

/// The plain letters for accented Latin letters (Latin-1 and Latin
/// Extended-A, which covers most European languages).
fn fold(c: char) -> Option<&'static str> {
    Some(match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ð' | 'ď' | 'đ' => "d",
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ß' => "ss",
        'ś' | 'ŝ' | 'ş' | 'š' => "s",
        'ţ' | 'ť' | 'ŧ' => "t",
        'þ' => "th",
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

/// Games the user adds are told apart by what they start.
fn added_id(target: &str) -> String {
    target.trim().to_lowercase()
}

/// A short stable fingerprint of an artwork file's path and its last change.
pub fn artwork_key(path: &str) -> String {
    let modified = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_secs());
    // FNV-1a: tiny, and the same on every run.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in path.bytes().chain(modified.to_le_bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::Launch;

    fn store() -> Store {
        Store::in_memory().unwrap()
    }

    fn found(id: &str, title: &str, last_played: Option<i64>, minutes: Option<u32>) -> FoundGame {
        FoundGame {
            source: Source::Steam,
            source_id: id.into(),
            title: title.into(),
            install_dir: None,
            launch: Launch::address(format!("steam://rungameid/{id}")),
            last_played,
            playtime_minutes: minutes,
            size_bytes: None,
            cover: None,
            wide_art: None,
        }
    }

    fn titles(rows: &[GameRow]) -> Vec<&str> {
        rows.iter().map(|row| row.title.as_str()).collect()
    }

    #[test]
    fn syncing_adds_updates_and_hides_games() {
        let store = store();
        store
            .sync_source(
                Source::Steam,
                &[
                    found("1", "Alpha", Some(100), Some(60)),
                    found("2", "Beta", None, None),
                ],
                1_000,
            )
            .unwrap();
        let all = Query::default();
        assert_eq!(store.count(&all).unwrap(), 2);

        // Beta was uninstalled; Alpha's playtime is unknown this time.
        store
            .sync_source(Source::Steam, &[found("1", "Alpha", Some(50), None)], 2_000)
            .unwrap();
        let rows = store.page(&all, 0, 10).unwrap();
        assert_eq!(titles(&rows), ["Alpha"]);
        assert_eq!(rows[0].last_played_at, Some(100), "keeps the later date");
        assert_eq!(rows[0].playtime_minutes, Some(60), "keeps what it knew");

        // Beta comes back with its row, not a new one.
        store
            .sync_source(Source::Steam, &[found("2", "Beta", None, None)], 3_000)
            .unwrap();
        assert_eq!(store.count(&all).unwrap(), 1);
        let ids: i64 = store
            .connection
            .query_row("SELECT COUNT(*) FROM games", [], |row| row.get(0))
            .unwrap();
        assert_eq!(ids, 2);
    }

    #[test]
    fn sorts_filters_and_searches() {
        let store = store();
        store
            .sync_source(
                Source::Steam,
                &[
                    found("1", "Zephyr", Some(300), Some(10)),
                    found("2", "Ärger Island", Some(100), Some(500)),
                    found("3", "Bramble", None, None),
                ],
                1_000,
            )
            .unwrap();
        let added = store
            .add_game(
                &NewGame {
                    title: "Tidewater".into(),
                    target: r"C:\Games\Tidewater\tidewater.exe".into(),
                    args: Some("  ".into()),
                    working_dir: None,
                    cover: None,
                },
                5_000,
            )
            .unwrap();

        let sorted = |sort| {
            let query = Query {
                sort,
                ..Query::default()
            };
            titles(&store.page(&query, 0, 10).unwrap())
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        // The newly added game counts as the most recent; games found at the
        // first scan don't.
        assert_eq!(
            sorted(Sort::LastPlayed),
            ["Tidewater", "Zephyr", "Ärger Island", "Bramble"]
        );
        assert_eq!(
            sorted(Sort::Name),
            ["Ärger Island", "Bramble", "Tidewater", "Zephyr"]
        );
        assert_eq!(sorted(Sort::Playtime)[0], "Ärger Island");
        assert_eq!(sorted(Sort::RecentlyAdded)[0], "Tidewater");

        let search = |text: &str| {
            let query = Query {
                search: text.into(),
                ..Query::default()
            };
            store.count(&query).unwrap()
        };
        assert_eq!(search("ärger"), 1);
        assert_eq!(search("ÄRGER"), 1, "ignores case in every language");
        assert_eq!(search("arger"), 1, "ignores accents");
        assert_eq!(search("%"), 0, "no wildcards");
        assert_eq!(search("e"), 4);

        let steam = Query {
            source: Some(Source::Steam),
            ..Query::default()
        };
        assert_eq!(store.count(&steam).unwrap(), 3);
        assert_eq!(store.counts().unwrap()[&Source::Custom], 1);

        let recent = store.recent(4).unwrap();
        assert_eq!(titles(&recent), ["Zephyr", "Ärger Island"]);

        // Paging returns each game once.
        let first = store.page(&Query::default(), 0, 2).unwrap();
        let second = store.page(&Query::default(), 2, 2).unwrap();
        assert_eq!(titles(&first), ["Tidewater", "Zephyr"]);
        assert_eq!(titles(&second), ["Ärger Island", "Bramble"]);

        assert_eq!(store.launch_info(added).unwrap().unwrap().args, None);
    }

    #[test]
    fn added_games_are_found_removed_and_checked() {
        let store = store();
        let exe = std::env::current_exe().unwrap().display().to_string();
        let game = NewGame {
            title: " Paper Lanterns ".into(),
            target: exe.clone(),
            args: Some("-windowed".into()),
            working_dir: None,
            cover: None,
        };
        let id = store.add_game(&game, 10).unwrap();
        assert_eq!(store.find_added(&exe.to_uppercase()).unwrap(), Some(id));
        assert_eq!(
            store.launch_info(id).unwrap().unwrap().title,
            "Paper Lanterns"
        );

        let gone = store
            .add_game(
                &NewGame {
                    target: r"Z:\Not here\game.exe".into(),
                    ..game.clone()
                },
                10,
            )
            .unwrap();
        store.check_added_games().unwrap();
        assert!(
            store.launch_info(gone).unwrap().is_none(),
            "hidden when its file is gone"
        );
        assert!(store.launch_info(id).unwrap().is_some());

        assert!(store.remove_added(id).unwrap());
        assert!(store.launch_info(id).unwrap().is_none());
    }

    #[test]
    fn store_games_cannot_be_removed() {
        let store = store();
        store
            .sync_source(Source::Steam, &[found("1", "Alpha", None, None)], 1)
            .unwrap();
        let id = store.page(&Query::default(), 0, 1).unwrap()[0].id;
        assert!(!store.remove_added(id).unwrap());
    }

    #[test]
    fn artwork_keys_are_stable_and_follow_the_file() {
        assert_eq!(
            artwork_key(r"Z:\nothing.jpg"),
            artwork_key(r"Z:\nothing.jpg")
        );
        assert_ne!(artwork_key(r"Z:\a.jpg"), artwork_key(r"Z:\b.jpg"));
    }
}
