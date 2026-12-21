//! The numbers on the Analytics page: everything about how the user plays, over
//! all their games. Hidden games and software are left out.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::library::{GameRow, SHOWN_ANYWHERE, game_row, row_columns};
use crate::playtime::TOTAL_MINUTES;
use crate::source::Source;
use crate::store::{Store, StoreError};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LongestSession {
    pub title: String,
    pub seconds: i64,
    pub ended_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceMinutes {
    pub source: Source,
    pub minutes: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopGame {
    #[serde(flatten)]
    pub row: GameRow,
    /// Uninstalled games keep their hours, but have no page to open.
    pub installed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analytics {
    /// The stores' count and Atelier's, put together.
    pub total_minutes: i64,
    pub games_played: u32,
    /// Seconds played in each stretch asked for, as Atelier saw it.
    pub days: Vec<i64>,
    pub longest: Option<LongestSession>,
    pub achievements_done: i64,
    pub achievements_total: i64,
    pub achievement_games: u32,
    pub top: Vec<TopGame>,
    /// The store with the most hours first.
    pub sources: Vec<SourceMinutes>,
    pub installed: u32,
    pub favorites: u32,
    pub size_bytes: i64,
}

impl Store {
    /// `edges` are the moments between days, oldest first. `top` is how many of
    /// the most played games to list.
    pub fn analytics(&self, edges: &[i64], top: u32) -> Result<Analytics, StoreError> {
        let (total_minutes, games_played) = self.connection.query_row(
            &format!(
                "SELECT COALESCE(SUM(minutes), 0), COUNT(minutes)
                 FROM (SELECT {TOTAL_MINUTES} AS minutes FROM games WHERE {SHOWN_ANYWHERE})"
            ),
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let (achievements_done, achievements_total, achievement_games) =
            self.connection.query_row(
                &format!(
                    "SELECT COALESCE(SUM(COALESCE(achievements_done, 0)), 0),
                         COALESCE(SUM(achievements_total), 0), COUNT(achievements_total)
                     FROM games WHERE {SHOWN_ANYWHERE}"
                ),
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
        let (installed, favorites, size_bytes) = self.connection.query_row(
            &format!(
                "SELECT COUNT(*), COALESCE(SUM(favorite), 0), COALESCE(SUM(size_bytes), 0)
                 FROM games WHERE installed = 1 AND {SHOWN_ANYWHERE}"
            ),
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let longest = self
            .connection
            .query_row(
                &format!(
                    "SELECT COALESCE(custom_title, title), seconds, ended_at
                     FROM sessions JOIN games ON games.id = game_id
                     WHERE {SHOWN_ANYWHERE} ORDER BY seconds DESC, ended_at DESC LIMIT 1"
                ),
                [],
                |row| {
                    Ok(LongestSession {
                        title: row.get(0)?,
                        seconds: row.get(1)?,
                        ended_at: row.get(2)?,
                    })
                },
            )
            .optional()?;
        Ok(Analytics {
            total_minutes,
            games_played,
            days: self.played_between(edges)?,
            longest,
            achievements_done,
            achievements_total,
            achievement_games,
            top: self.most_played(top)?,
            sources: self.minutes_per_source()?,
            installed,
            favorites,
            size_bytes,
        })
    }

    fn played_between(&self, edges: &[i64]) -> Result<Vec<i64>, StoreError> {
        let mut days = vec![0; edges.len().saturating_sub(1)];
        let (Some(&first), Some(&end)) = (edges.first(), edges.last()) else {
            return Ok(days);
        };
        let mut select = self.connection.prepare(&format!(
            "SELECT started_at, ended_at, seconds FROM sessions JOIN games ON games.id = game_id
             WHERE ended_at > ?1 AND started_at < ?2 AND {SHOWN_ANYWHERE}"
        ))?;
        let mut rows = select.query([first, end])?;
        while let Some(row) = rows.next()? {
            crate::playtime::share_out((row.get(0)?, row.get(1)?, row.get(2)?), edges, &mut days);
        }
        Ok(days)
    }

    fn most_played(&self, limit: u32) -> Result<Vec<TopGame>, StoreError> {
        let mut select = self.connection.prepare(&format!(
            "SELECT {}, installed FROM games
             WHERE {SHOWN_ANYWHERE} AND total_minutes > 0
             ORDER BY total_minutes DESC, sort_title LIMIT ?1",
            row_columns()
        ))?;
        let games = select
            .query_map(params![limit], |row| {
                Ok(TopGame {
                    row: game_row(row)?,
                    installed: row.get(8)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(games)
    }

    fn minutes_per_source(&self) -> Result<Vec<SourceMinutes>, StoreError> {
        let mut select = self.connection.prepare(&format!(
            "SELECT store, SUM(minutes) FROM
                 (SELECT store, {TOTAL_MINUTES} AS minutes FROM games WHERE {SHOWN_ANYWHERE})
             GROUP BY store HAVING SUM(minutes) > 0 ORDER BY 2 DESC"
        ))?;
        let rows = select
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(store, minutes)| {
                Source::parse(&store).map(|source| SourceMinutes { source, minutes })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{Art, FoundGame, Launch};
    use std::time::Duration;

    fn found(source: Source, id: &str, minutes: Option<u32>) -> FoundGame {
        FoundGame {
            source,
            source_id: id.into(),
            title: format!("Game {id}"),
            install_dir: None,
            launch: Launch::address(format!("steam://rungameid/{id}")),
            last_played: None,
            playtime_minutes: minutes,
            size_bytes: Some(1_000),
            achievements: minutes.map(|_| (3, 10)),
            art: Art::default(),
        }
    }

    fn play(store: &Store, game: i64, start: i64, minutes: u64) {
        let mut session = store.begin_session(game, start).unwrap();
        session.add(Duration::from_secs(minutes * 60), false);
        store
            .save_session(&mut session, start + minutes as i64 * 60)
            .unwrap();
    }

    #[test]
    fn an_empty_library_has_empty_numbers() {
        let store = Store::in_memory().unwrap();
        let numbers = store.analytics(&[0, 10, 20], 5).unwrap();
        assert_eq!(numbers.total_minutes, 0);
        assert_eq!(numbers.days, [0, 0]);
        assert_eq!(numbers.longest, None);
        assert!(numbers.top.is_empty() && numbers.sources.is_empty());
    }

    #[test]
    fn adds_up_every_game_that_is_shown() {
        let store = Store::in_memory().unwrap();
        let steam = [
            found(Source::Steam, "1", Some(100)),
            found(Source::Steam, "2", None),
            found(Source::Steam, "3", Some(900)),
        ];
        store.sync_source(Source::Steam, &steam, 0).unwrap();
        store
            .sync_source(Source::Epic, &[found(Source::Epic, "4", Some(300))], 0)
            .unwrap();
        store.set_hidden(3, true).unwrap();
        store.set_favorite(1, true).unwrap();
        // Two hours over midnight, at 10,000, and one hour of a hidden game.
        play(&store, 2, 10_000 - 3_600, 120);
        play(&store, 3, 10_000, 180);

        let numbers = store.analytics(&[0, 10_000, 96_400], 5).unwrap();
        assert_eq!(numbers.total_minutes, 100 + 120 + 300);
        assert_eq!(numbers.games_played, 3);
        assert_eq!(numbers.days, [3_600, 3_600]);
        let longest = numbers.longest.unwrap();
        assert_eq!((longest.title.as_str(), longest.seconds), ("Game 2", 7_200));
        assert_eq!(
            (numbers.achievements_done, numbers.achievements_total),
            (6, 20)
        );
        assert_eq!(numbers.achievement_games, 2);
        let top: Vec<i64> = numbers.top.iter().map(|game| game.row.id).collect();
        assert_eq!(top, [4, 2, 1]);
        assert_eq!(numbers.sources[0].source, Source::Epic);
        assert_eq!(numbers.sources[1].minutes, 220);
        assert_eq!((numbers.installed, numbers.favorites), (3, 1));
        assert_eq!(numbers.size_bytes, 3_000);
    }

    #[test]
    fn uninstalled_games_keep_their_hours() {
        let store = Store::in_memory().unwrap();
        let game = [found(Source::Steam, "1", Some(100))];
        store.sync_source(Source::Steam, &game, 0).unwrap();
        store.sync_source(Source::Steam, &[], 0).unwrap();
        let numbers = store.analytics(&[], 5).unwrap();
        assert_eq!(numbers.total_minutes, 100);
        assert_eq!(numbers.installed, 0);
        assert!(!numbers.top[0].installed);
    }
}
