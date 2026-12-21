//! The game library in the database: keeping it in step with the stores, and
//! the queries the library page makes. The page asks for one screenful at a
//! time, so the interface never holds the whole library.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{OptionalExtension, Row, params, params_from_iter};
use serde::{Deserialize, Serialize};

use crate::detect::{FoundGame, is_address};
use crate::metadata::{Details, Reviews};
use crate::playtime::TOTAL_MINUTES;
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
    pub favorites: bool,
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
    /// The store's count and Atelier's, put together.
    pub playtime_minutes: Option<u32>,
    /// Changes when the artwork file changes, so the interface reloads it.
    pub cover: Option<String>,
    pub wide: Option<String>,
    pub favorite: bool,
}

/// What a game's own page needs, besides what a store says about it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePage {
    #[serde(flatten)]
    pub row: GameRow,
    pub hero: Option<String>,
    pub logo: Option<String>,
    pub install_dir: Option<String>,
    pub size_bytes: Option<i64>,
    /// 0 for games that were already installed at the first scan.
    pub added_at: i64,
    pub achievements_done: Option<u32>,
    pub achievements_total: Option<u32>,
    pub cover_choice: CoverChoice,
    /// Start options, for games the user added.
    pub args: Option<String>,
    /// The program or address that starts it.
    pub target: String,
    pub direct_start: bool,
}

/// Where a game's cover comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CoverChoice {
    /// The store's, or one found online.
    #[default]
    Auto,
    /// The title on a plain cover.
    Plain,
    /// A picture the user chose.
    Picture,
}

impl CoverChoice {
    fn as_str(self) -> &'static str {
        match self {
            CoverChoice::Auto => "auto",
            CoverChoice::Plain => "plain",
            CoverChoice::Picture => "picture",
        }
    }
}

/// What the user can change about a game.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    pub title: String,
    pub cover: CoverChoice,
    /// With `Picture`: a newly chosen file, or `None` to keep the current one.
    pub picture: Option<String>,
    /// Only used for games the user added.
    pub args: Option<String>,
}

/// A game that isn't shown in the library.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenGame {
    pub id: i64,
    pub source: Source,
    pub title: String,
    /// Atelier hid it because it isn't a game; the user didn't.
    pub not_a_game: bool,
}

/// Something downloaded about a game, with when. `value` is `None` when the
/// store has nothing about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved<T> {
    pub at: i64,
    pub value: Option<T>,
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
    /// The user chose to start it without its store.
    pub direct_start: bool,
}

/// A game the user adds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGame {
    pub title: String,
    pub target: String,
    pub args: Option<String>,
    pub working_dir: Option<String>,
    pub cover: CoverChoice,
    pub picture: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Artwork {
    Cover,
    Wide,
    Hero,
    Logo,
}

/// Each picture: what the user chose, then the store's own file, then what
/// Atelier downloaded.
const COVER: &str = "CASE cover_choice
     WHEN 'plain' THEN NULL
     WHEN 'picture' THEN custom_cover
     ELSE COALESCE(cover_source, fetched_cover) END";
const WIDE: &str = "COALESCE(wide_source, fetched_wide)";
const HERO: &str = "COALESCE(hero_source, fetched_hero)";
const LOGO: &str = "logo_source";
const TITLE: &str = "COALESCE(custom_title, title)";
/// Installed, and neither hidden by the user nor something like OBS Studio.
const SHOWN: &str = "installed = 1 AND COALESCE(hidden, not_a_game) = 0";
/// The same, for numbers that also count games that were uninstalled.
pub(crate) const SHOWN_ANYWHERE: &str = "COALESCE(hidden, not_a_game) = 0";

pub(crate) fn row_columns() -> String {
    format!(
        "id, store, {TITLE}, last_played_at, {TOTAL_MINUTES} AS total_minutes,
         {COVER}, {WIDE}, favorite"
    )
}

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
                     size_bytes, cover_source, wide_source, hero_source, logo_source,
                     achievements_done, achievements_total, installed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                     ?17, ?18, 1)
                 ON CONFLICT (store, store_id) DO UPDATE SET
                     title = excluded.title,
                     sort_title = CASE WHEN custom_title IS NULL
                                  THEN excluded.sort_title ELSE sort_title END,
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
                     hero_source = excluded.hero_source,
                     logo_source = excluded.logo_source,
                     achievements_done = excluded.achievements_done,
                     achievements_total = excluded.achievements_total,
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
                    fold_title(&game.title),
                    path(&game.install_dir),
                    game.launch.target,
                    game.launch.args,
                    path(&game.launch.working_dir),
                    added_at,
                    game.last_played,
                    game.playtime_minutes,
                    game.size_bytes.map(|size| size as i64),
                    path(&game.art.cover),
                    path(&game.art.wide),
                    path(&game.art.hero),
                    path(&game.art.logo),
                    game.achievements.map(|(done, _)| done),
                    game.achievements.map(|(_, total)| total),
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
            Sort::Playtime => "COALESCE(total_minutes, 0) DESC, sort_title, id",
            Sort::RecentlyAdded => "id DESC",
        };
        values.push(Value::Integer(limit.into()));
        values.push(Value::Integer(offset.into()));
        let mut select = self.connection.prepare(&format!(
            "SELECT {} FROM games WHERE {filter} ORDER BY {order} LIMIT ? OFFSET ?",
            row_columns()
        ))?;
        let rows = select
            .query_map(params_from_iter(values), game_row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Games most recently played, for the row at the top.
    pub fn recent(&self, limit: u32) -> Result<Vec<GameRow>, StoreError> {
        let mut select = self.connection.prepare(&format!(
            "SELECT {} FROM games
             WHERE {SHOWN} AND last_played_at IS NOT NULL
             ORDER BY last_played_at DESC, id LIMIT ?1",
            row_columns()
        ))?;
        let rows = select
            .query_map([limit], game_row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn favorite_count(&self) -> Result<u32, StoreError> {
        self.count(&Query {
            favorites: true,
            ..Query::default()
        })
    }

    /// Everything about one game that's in this table.
    pub fn game(&self, id: i64) -> Result<Option<GamePage>, StoreError> {
        Ok(self
            .connection
            .query_row(
                &format!(
                    "SELECT {}, {HERO}, {LOGO}, install_dir, size_bytes, added_at,
                         achievements_done, achievements_total, cover_choice, launch_args,
                         launch_target, direct_start
                     FROM games WHERE id = ?1 AND installed = 1",
                    row_columns()
                ),
                [id],
                |row| {
                    Ok(GamePage {
                        row: game_row(row)?,
                        hero: art_key(row, 8)?,
                        logo: art_key(row, 9)?,
                        install_dir: row.get(10)?,
                        size_bytes: row.get(11)?,
                        added_at: row.get(12)?,
                        achievements_done: row.get(13)?,
                        achievements_total: row.get(14)?,
                        cover_choice: match row.get::<_, String>(15)?.as_str() {
                            "plain" => CoverChoice::Plain,
                            "picture" => CoverChoice::Picture,
                            _ => CoverChoice::Auto,
                        },
                        args: row.get(16)?,
                        target: row.get(17)?,
                        direct_start: row.get(18)?,
                    })
                },
            )
            .optional()?)
    }

    /// True if the stores should be asked again: for a new name, or for a cover
    /// that wasn't wanted before.
    pub fn edit(&self, id: i64, edit: &Edit) -> Result<bool, StoreError> {
        let title = edit.title.trim();
        let ask_again = self.connection.query_row(
            &format!(
                "SELECT {TITLE} != ?2 OR (?3 = 'auto' AND cover_choice != 'auto')
                 FROM games WHERE id = ?1"
            ),
            params![id, title, edit.cover.as_str()],
            |row| row.get(0),
        )?;
        if ask_again {
            // Remembered, for when there's no internet now.
            self.connection.execute(
                "UPDATE metadata SET fetched_at = 0 WHERE game_id = ?1",
                [id],
            )?;
        }
        self.connection.execute(
            // Typing the store's own name again goes back to following it.
            "UPDATE games SET
                 custom_title = CASE WHEN title = ?2 THEN NULL ELSE ?2 END,
                 sort_title = ?3,
                 cover_choice = ?4,
                 custom_cover = COALESCE(?5, custom_cover),
                 launch_args = CASE WHEN store = 'custom' THEN ?6 ELSE launch_args END
             WHERE id = ?1",
            params![
                id,
                title,
                fold_title(title),
                edit.cover.as_str(),
                edit.picture,
                edit.args.as_deref().filter(|args| !args.trim().is_empty()),
            ],
        )?;
        Ok(ask_again)
    }

    pub fn set_favorite(&self, id: i64, on: bool) -> Result<(), StoreError> {
        self.set_column("favorite", id, on)
    }

    pub fn set_hidden(&self, id: i64, on: bool) -> Result<(), StoreError> {
        self.set_column("hidden", id, on)
    }

    pub fn set_direct_start(&self, id: i64, on: bool) -> Result<(), StoreError> {
        self.set_column("direct_start", id, on)
    }

    fn set_column(&self, column: &'static str, id: i64, on: bool) -> Result<(), StoreError> {
        self.connection.execute(
            &format!("UPDATE games SET {column} = ?2 WHERE id = ?1"),
            params![id, on],
        )?;
        Ok(())
    }

    /// Installed games that aren't shown, for Settings.
    pub fn hidden_games(&self) -> Result<Vec<HiddenGame>, StoreError> {
        let mut select = self.connection.prepare(&format!(
            "SELECT id, store, {TITLE}, hidden IS NULL FROM games
             WHERE installed = 1 AND COALESCE(hidden, not_a_game) = 1 ORDER BY sort_title"
        ))?;
        let games = select
            .query_map([], |row| {
                Ok(HiddenGame {
                    id: row.get(0)?,
                    source: source_in(row, 1)?,
                    title: row.get(2)?,
                    not_a_game: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(games)
    }

    /// The folders and programs the library already has, to leave them out of
    /// "Found on this PC".
    pub fn known_places(&self) -> Result<Vec<String>, StoreError> {
        let mut select = self.connection.prepare(
            "SELECT COALESCE(install_dir, launch_target) FROM games WHERE installed = 1",
        )?;
        let places = select
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(places.iter().map(|place| place.to_lowercase()).collect())
    }

    /// What a store said about a game, or `None` if nobody asked yet.
    pub fn details(&self, id: i64) -> Result<Option<Saved<Details>>, StoreError> {
        self.saved(id, "details")
    }

    pub fn reviews(&self, id: i64) -> Result<Option<Saved<Reviews>>, StoreError> {
        self.saved(id, "reviews")
    }

    fn saved<T: serde::de::DeserializeOwned>(
        &self,
        id: i64,
        column: &'static str,
    ) -> Result<Option<Saved<T>>, StoreError> {
        Ok(self
            .connection
            .query_row(
                &format!("SELECT fetched_at, {column} FROM metadata WHERE game_id = ?1"),
                [id],
                |row| Ok((row.get(0)?, row.get::<_, Option<String>>(1)?)),
            )
            .optional()?
            .map(|(at, json)| Saved {
                at,
                value: json.and_then(|json| serde_json::from_str(&json).ok()),
            }))
    }

    /// Saves what a store answered. "Nothing" never erases what was known, for
    /// games that left the store or that got a name of the user's own.
    ///
    /// True if this is about a different game than before, after a new name.
    /// Then the old reviews and pictures are forgotten.
    pub fn save_details(
        &self,
        id: i64,
        details: Option<&Details>,
        now: i64,
    ) -> Result<bool, StoreError> {
        let old = self.details(id)?.and_then(|saved| saved.value);
        if details.is_none() && old.is_some() {
            self.connection.execute(
                "UPDATE metadata SET fetched_at = ?2 WHERE game_id = ?1",
                [id, now],
            )?;
            return Ok(false);
        }
        let other_game = old
            .zip(details)
            .is_some_and(|(old, new)| old.steam_appid != new.steam_appid);
        if other_game {
            self.connection.execute(
                "UPDATE metadata SET reviews = NULL WHERE game_id = ?1",
                [id],
            )?;
            self.connection.execute(
                "UPDATE games SET fetched_cover = NULL, fetched_wide = NULL, fetched_hero = NULL
                 WHERE id = ?1",
                [id],
            )?;
        }
        self.connection.execute(
            "INSERT INTO metadata (game_id, fetched_at, details) VALUES (?1, ?2, ?3)
             ON CONFLICT (game_id) DO UPDATE SET
                 fetched_at = excluded.fetched_at, details = excluded.details",
            params![
                id,
                now,
                details.and_then(|details| serde_json::to_string(details).ok())
            ],
        )?;
        self.set_column("not_a_game", id, details.is_some_and(|d| d.software))?;
        Ok(other_game)
    }

    pub fn save_reviews(&self, id: i64, reviews: &Reviews) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE metadata SET reviews = ?2 WHERE game_id = ?1",
            params![id, serde_json::to_string(reviews).ok()],
        )?;
        Ok(())
    }

    /// Records a downloaded picture.
    pub fn save_picture(&self, id: i64, kind: Artwork, file: &str) -> Result<(), StoreError> {
        let column = match kind {
            Artwork::Cover => "fetched_cover",
            Artwork::Wide => "fetched_wide",
            Artwork::Hero => "fetched_hero",
            Artwork::Logo => return Ok(()),
        };
        self.connection.execute(
            &format!("UPDATE games SET {column} = ?2 WHERE id = ?1"),
            params![id, file],
        )?;
        Ok(())
    }

    /// Forgets everything downloaded, after its files were deleted.
    pub fn forget_downloads(&self) -> Result<(), StoreError> {
        self.connection.execute_batch(
            "UPDATE games SET fetched_cover = NULL, fetched_wide = NULL, fetched_hero = NULL;
             UPDATE metadata SET fetched_at = 0;",
        )?;
        Ok(())
    }

    /// Games that show their title because no cover was found.
    pub fn without_cover(&self) -> Result<Vec<i64>, StoreError> {
        let mut select = self.connection.prepare(&format!(
            "SELECT id FROM games WHERE {SHOWN} AND cover_choice = 'auto' AND {COVER} IS NULL"
        ))?;
        let ids = select
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(ids)
    }

    /// Installed games nobody has asked a store about yet.
    pub fn without_details(&self) -> Result<Vec<i64>, StoreError> {
        let mut select = self.connection.prepare(
            "SELECT id FROM games LEFT JOIN metadata ON game_id = id
             WHERE installed = 1 AND COALESCE(fetched_at, 0) = 0
             ORDER BY COALESCE(last_played_at, added_at) DESC, id",
        )?;
        let ids = select
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(ids)
    }

    /// Installed games per store, for the filters.
    pub fn counts(&self) -> Result<HashMap<Source, u32>, StoreError> {
        let mut select = self.connection.prepare(&format!(
            "SELECT store, COUNT(*) FROM games WHERE {SHOWN} GROUP BY store"
        ))?;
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
                &format!(
                    "SELECT id, store, {TITLE}, launch_target, launch_args, working_dir,
                         install_dir, direct_start
                     FROM games WHERE id = ?1 AND installed = 1"
                ),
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
                        direct_start: row.get(7)?,
                    })
                },
            )
            .optional()?)
    }

    /// The file a game's cover or wide picture is made from.
    pub fn artwork_source(&self, id: i64, kind: Artwork) -> Result<Option<String>, StoreError> {
        let column = match kind {
            Artwork::Cover => COVER,
            Artwork::Wide => WIDE,
            Artwork::Hero => HERO,
            Artwork::Logo => LOGO,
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
                 working_dir, cover_choice, custom_cover, added_at, installed)
             VALUES ('custom', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1)
             ON CONFLICT (store, store_id) DO UPDATE SET
                 title = excluded.title, sort_title = excluded.sort_title,
                 launch_args = excluded.launch_args, working_dir = excluded.working_dir,
                 cover_choice = excluded.cover_choice, custom_cover = excluded.custom_cover,
                 custom_title = NULL, hidden = NULL, added_at = excluded.added_at,
                 installed = 1",
            params![
                added_id(&game.target),
                title,
                fold_title(title),
                game.target,
                game.args.as_deref().filter(|args| !args.trim().is_empty()),
                game.working_dir,
                game.cover.as_str(),
                game.picture,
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
    let mut filter = String::from(SHOWN);
    let mut values = Vec::new();
    if let Some(source) = query.source {
        filter.push_str(" AND store = ?");
        values.push(Value::Text(source.as_str().into()));
    }
    if query.favorites {
        filter.push_str(" AND favorite = 1");
    }
    let search = fold_title(query.search.trim());
    if !search.is_empty() {
        filter.push_str(" AND instr(sort_title, ?) > 0");
        values.push(Value::Text(search));
    }
    (filter, values)
}

pub(crate) fn game_row(row: &Row<'_>) -> rusqlite::Result<GameRow> {
    Ok(GameRow {
        id: row.get(0)?,
        source: source_in(row, 1)?,
        title: row.get(2)?,
        last_played_at: row.get(3)?,
        playtime_minutes: row.get(4)?,
        cover: art_key(row, 5)?,
        wide: art_key(row, 6)?,
        favorite: row.get(7)?,
    })
}

fn art_key(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<String>> {
    Ok(row
        .get::<_, Option<String>>(index)?
        .map(|path| artwork_key(&path)))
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
pub(crate) fn fold_title(title: &str) -> String {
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

/// A short stable fingerprint of a text, like a link.
pub fn text_key(text: &str) -> String {
    fingerprint(text.bytes())
}

/// A short stable fingerprint of an artwork file's path and its last change.
pub fn artwork_key(path: &str) -> String {
    let modified = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_secs());
    fingerprint(path.bytes().chain(modified.to_le_bytes()))
}

/// FNV-1a: tiny, and the same on every run.
fn fingerprint(bytes: impl Iterator<Item = u8>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{Art, Launch};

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
            achievements: None,
            art: Art::default(),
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
                    cover: CoverChoice::Auto,
                    picture: None,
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
            cover: CoverChoice::Plain,
            picture: None,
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
    fn a_scan_never_undoes_what_the_user_changed() {
        let store = store();
        let scan = |title| {
            store
                .sync_source(Source::Steam, &[found("1", title, None, None)], 1)
                .unwrap();
        };
        scan("Alpha");
        let id = store.page(&Query::default(), 0, 1).unwrap()[0].id;
        let edit = Edit {
            title: " Ömega ".into(),
            cover: CoverChoice::Plain,
            picture: None,
            args: Some("-ignored".into()),
        };
        store.edit(id, &edit).unwrap();
        store.set_favorite(id, true).unwrap();
        store.set_direct_start(id, true).unwrap();
        scan("Alpha Deluxe");

        let game = store.game(id).unwrap().unwrap();
        assert_eq!(game.row.title, "Ömega");
        assert_eq!(game.cover_choice, CoverChoice::Plain);
        assert_eq!(game.args, None, "store games have no start options");
        assert!(game.row.favorite && game.direct_start);
        assert!(store.launch_info(id).unwrap().unwrap().direct_start);
        let search = |text: &str| {
            let query = Query {
                search: text.into(),
                favorites: true,
                ..Query::default()
            };
            store.count(&query).unwrap()
        };
        assert_eq!((search("omega"), search("alpha")), (1, 0));

        // The store's own name follows the store again.
        let original = Edit {
            title: "Alpha Deluxe".into(),
            ..edit
        };
        store.edit(id, &original).unwrap();
        scan("Alpha Gold");
        assert_eq!(store.game(id).unwrap().unwrap().row.title, "Alpha Gold");
    }

    #[test]
    fn covers_come_from_the_best_place() {
        let store = store();
        let mut game = found("1", "Alpha", None, None);
        store
            .sync_source(Source::Steam, &[game.clone()], 1)
            .unwrap();
        let id = store.page(&Query::default(), 0, 1).unwrap()[0].id;
        let cover = || store.artwork_source(id, Artwork::Cover).unwrap();
        assert_eq!(cover(), None);
        store
            .save_picture(id, Artwork::Cover, "fetched.jpg")
            .unwrap();
        assert_eq!(cover().as_deref(), Some("fetched.jpg"));
        game.art.cover = Some("store.jpg".into());
        store.sync_source(Source::Steam, &[game], 2).unwrap();
        assert_eq!(cover().as_deref(), Some("store.jpg"));
        let mut edit = Edit {
            title: "Alpha".into(),
            cover: CoverChoice::Picture,
            picture: Some("mine.png".into()),
            args: None,
        };
        store.edit(id, &edit).unwrap();
        assert_eq!(cover().as_deref(), Some("mine.png"));
        // Saving again without choosing a new file keeps it.
        edit.picture = None;
        store.edit(id, &edit).unwrap();
        assert_eq!(cover().as_deref(), Some("mine.png"));
        edit.cover = CoverChoice::Plain;
        store.edit(id, &edit).unwrap();
        assert_eq!(cover(), None);
    }

    #[test]
    fn software_is_hidden_until_the_user_says_otherwise() {
        let store = store();
        store
            .sync_source(
                Source::Steam,
                &[
                    found("1", "Game", Some(5), None),
                    found("2", "Tool", Some(9), None),
                ],
                1,
            )
            .unwrap();
        assert_eq!(store.without_details().unwrap().len(), 2);
        let tool = store.recent(1).unwrap()[0].id;
        let software = Details {
            software: true,
            ..Details::default()
        };
        store.save_details(tool, Some(&software), 10).unwrap();
        assert_eq!(store.count(&Query::default()).unwrap(), 1);
        assert_eq!(store.counts().unwrap()[&Source::Steam], 1);
        assert_eq!(titles(&store.recent(4).unwrap()), ["Game"]);
        let hidden = store.hidden_games().unwrap();
        assert!(hidden.len() == 1 && hidden[0].not_a_game);

        store.set_hidden(tool, false).unwrap();
        store.save_details(tool, Some(&software), 20).unwrap();
        assert_eq!(store.count(&Query::default()).unwrap(), 2, "stays shown");
        store.set_hidden(tool, true).unwrap();
        assert!(!store.hidden_games().unwrap()[0].not_a_game);
    }

    #[test]
    fn details_and_reviews_are_kept() {
        let store = store();
        store
            .sync_source(Source::Steam, &[found("1", "Alpha", None, None)], 1)
            .unwrap();
        let id = store.page(&Query::default(), 0, 1).unwrap()[0].id;
        assert_eq!(store.details(id).unwrap(), None);
        store.save_details(id, None, 10).unwrap();
        let nothing = store.details(id).unwrap().unwrap();
        assert_eq!((nothing.at, nothing.value), (10, None));
        let details = Details {
            description: "Hello".into(),
            ..Details::default()
        };
        store.save_details(id, Some(&details), 20).unwrap();
        let reviews = Reviews {
            total: 3,
            ..Reviews::default()
        };
        store.save_reviews(id, &reviews).unwrap();
        assert_eq!(store.details(id).unwrap().unwrap().value, Some(details));
        assert_eq!(store.reviews(id).unwrap().unwrap().value, Some(reviews));
        assert!(store.without_details().unwrap().is_empty());
        store.forget_downloads().unwrap();
        assert_eq!(store.without_details().unwrap(), [id]);
    }

    #[test]
    fn a_new_name_replaces_details_only_when_a_store_knows_it() {
        let store = store();
        store
            .sync_source(Source::Epic, &[found("1", "Alpha", None, None)], 1)
            .unwrap();
        let id = store.page(&Query::default(), 0, 1).unwrap()[0].id;
        let game = |appid: &str| Details {
            steam_appid: Some(appid.into()),
            ..Details::default()
        };
        let rename = |title: &str| {
            let edit = Edit {
                title: title.into(),
                cover: CoverChoice::Auto,
                picture: None,
                args: None,
            };
            store.edit(id, &edit).unwrap()
        };
        assert!(!store.save_details(id, Some(&game("10")), 10).unwrap());
        store.save_reviews(id, &Reviews::default()).unwrap();
        store.save_picture(id, Artwork::Cover, "a.img").unwrap();
        assert!(!rename("Alpha"), "the same name");

        assert!(rename("My Alpha"));
        assert_eq!(store.without_details().unwrap(), [id], "asked again");
        assert!(!store.save_details(id, None, 20).unwrap());
        assert_eq!(store.details(id).unwrap().unwrap().value, Some(game("10")));
        assert_eq!(store.details(id).unwrap().unwrap().at, 20);
        assert!(store.reviews(id).unwrap().unwrap().value.is_some());

        assert!(rename("Beta"));
        assert!(store.save_details(id, Some(&game("20")), 30).unwrap());
        assert_eq!(store.reviews(id).unwrap().unwrap().value, None);
        assert_eq!(store.artwork_source(id, Artwork::Cover).unwrap(), None);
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
