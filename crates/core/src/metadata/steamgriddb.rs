//! SteamGridDB: covers made by players, for games nobody else has art for. It
//! needs the user's own free key.

use serde::Deserialize;

use super::steam::percent_encode;

pub fn search_url(title: &str) -> String {
    format!(
        "https://www.steamgriddb.com/api/v2/search/autocomplete/{}",
        percent_encode(title)
    )
}

pub fn covers_url(game: u64) -> String {
    format!(
        "https://www.steamgriddb.com/api/v2/grids/game/{game}?dimensions=600x900&types=static&nsfw=false"
    )
}

#[derive(Deserialize)]
struct Answer<T> {
    #[serde(default)]
    success: bool,
    #[serde(default = "Vec::new")]
    data: Vec<T>,
}

fn read<T: for<'a> Deserialize<'a>>(json: &str) -> Result<Vec<T>, String> {
    let answer: Answer<T> = serde_json::from_str(json).map_err(|error| error.to_string())?;
    if answer.success {
        Ok(answer.data)
    } else {
        Err("SteamGridDB refused the request".into())
    }
}

/// The best match for a title. SteamGridDB sorts them itself.
pub fn game(json: &str) -> Result<Option<u64>, String> {
    #[derive(Deserialize)]
    struct Game {
        id: u64,
    }
    Ok(read::<Game>(json)?.first().map(|game| game.id))
}

pub fn cover(json: &str) -> Result<Option<String>, String> {
    #[derive(Deserialize)]
    struct Grid {
        url: String,
    }
    Ok(read::<Grid>(json)?
        .into_iter()
        .map(|grid| grid.url)
        .find(|url| url.starts_with("https://")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_matches_and_covers() {
        let games = r#"{"success":true,"data":[{"id":42,"name":"Tidewater"},{"id":43}]}"#;
        assert_eq!(game(games), Ok(Some(42)));
        assert_eq!(game(r#"{"success":true,"data":[]}"#), Ok(None));
        assert!(game(r#"{"success":false,"errors":["Authentication Required"]}"#).is_err());
        let grids = r#"{"success":true,"data":[{"id":1,"url":"https://cdn2.steamgriddb.com/grid/a.png","thumb":"x"}]}"#;
        assert_eq!(
            cover(grids),
            Ok(Some("https://cdn2.steamgriddb.com/grid/a.png".into()))
        );
    }
}
