//! Steam's public store pages: no account and no key needed.

use serde::Deserialize;
use serde_json::Value;

use super::{
    ArtLinks, Details, Photo, Review, Reviews, Trailer, plain_text, shorten, without_markup,
};
use crate::library::fold_title;

/// Genres Steam only uses for software. An entry with nothing else, like OBS
/// Studio ("Utilities", "Video Production"), isn't a game. Steam reports its
/// type as "game" all the same.
const SOFTWARE_GENRES: &[&str] = &[
    "50", // Accounting
    "51", // Animation & Modeling
    "52", // Audio Production
    "53", // Design & Illustration
    "54", // Education
    "55", // Photo Editing
    "56", // Software Training
    "57", // Utilities
    "58", // Video Production
    "59", // Web Publishing
    "60", // Game Development
];

const PHOTOS: usize = 14;
const REVIEWS: usize = 6;
const REVIEW_LENGTH: usize = 420;

pub fn details_url(appid: &str) -> String {
    format!("https://store.steampowered.com/api/appdetails?appids={appid}&l=english")
}

pub fn search_url(title: &str) -> String {
    format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        percent_encode(title)
    )
}

/// The service that replaced `/appreviews`, which Steam retired in 2026.
pub fn reviews_url(appid: &str) -> String {
    let input = format!(
        r#"{{"appid":{appid},"languages":["english"],"num_per_page":{REVIEWS},"day_range":365}}"#
    );
    format!(
        "https://api.steampowered.com/IUserReviewsService/GetAppReviews/v1/?input_json={}",
        percent_encode(&input)
    )
}

/// Everything except letters, digits and `-_.~` as %XX.
pub fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    success: bool,
    data: Option<Value>,
}

/// `Ok(None)` means Steam has no page for this id.
pub fn details(appid: &str, json: &str) -> Result<Option<Details>, String> {
    let mut answers: std::collections::HashMap<String, Answer> =
        serde_json::from_str(json).map_err(|error| error.to_string())?;
    let Some(data) = answers
        .remove(appid)
        .filter(|answer| answer.success)
        .and_then(|answer| answer.data)
    else {
        return Ok(None);
    };

    let text = |value: &Value| value.as_str().map(str::to_owned);
    let list = |key: &str| data[key].as_array().cloned().unwrap_or_default();
    let genres = list("genres");
    let genre_ids: Vec<String> = genres
        .iter()
        .filter_map(|genre| match &genre["id"] {
            Value::String(id) => Some(id.clone()),
            Value::Number(id) => Some(id.to_string()),
            _ => None,
        })
        .collect();
    // An empty list comes as [], not as an empty object.
    let needs = |key: &str| {
        text(&data["pc_requirements"][key])
            .map(|html| plain_text(&html))
            .filter(|text| !text.is_empty())
    };
    let asset = |name: &str| {
        format!("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{appid}/{name}")
    };

    Ok(Some(Details {
        steam_appid: Some(appid.to_owned()),
        description: text(&data["short_description"])
            .map(|html| plain_text(&html))
            .unwrap_or_default(),
        developers: list("developers").iter().filter_map(text).collect(),
        genres: genres
            .iter()
            .filter_map(|genre| text(&genre["description"]))
            .collect(),
        released: text(&data["release_date"]["date"]).filter(|date| !date.is_empty()),
        trailers: list("movies")
            .iter()
            .filter_map(|movie| {
                Some(Trailer {
                    name: text(&movie["name"]).unwrap_or_default(),
                    thumbnail: secure(text(&movie["thumbnail"])?)?,
                    stream: secure(text(&movie["hls_h264"])?)?,
                })
            })
            .collect(),
        photos: list("screenshots")
            .iter()
            .filter_map(|photo| {
                Some(Photo {
                    thumbnail: secure(text(&photo["path_thumbnail"])?)?,
                    full: secure(text(&photo["path_full"])?)?,
                })
            })
            .take(PHOTOS)
            .collect(),
        minimum: needs("minimum"),
        recommended: needs("recommended"),
        software: !genre_ids.is_empty()
            && genre_ids
                .iter()
                .all(|id| SOFTWARE_GENRES.contains(&id.as_str())),
        art: ArtLinks {
            cover: vec![
                asset("library_600x900_2x.jpg"),
                asset("library_600x900.jpg"),
            ],
            wide: text(&data["header_image"])
                .and_then(secure)
                .into_iter()
                .collect(),
            hero: vec![asset("library_hero.jpg")],
        },
    }))
}

/// Only https addresses are kept.
fn secure(url: String) -> Option<String> {
    match url.strip_prefix("http://") {
        Some(rest) => Some(format!("https://{rest}")),
        None => url.starts_with("https://").then_some(url),
    }
}

/// The app whose name is the same as `title`, ignoring capitals, accents and
/// signs like ™. Anything less certain is no match: wrong artwork is worse
/// than none.
pub fn find_in_search(title: &str, json: &str) -> Result<Option<String>, String> {
    #[derive(Deserialize)]
    struct Found {
        #[serde(default)]
        items: Vec<Item>,
    }
    #[derive(Deserialize)]
    struct Item {
        id: u64,
        name: String,
        #[serde(default, rename = "type")]
        kind: String,
    }
    let found: Found = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let wanted = comparable(title);
    if wanted.is_empty() {
        return Ok(None);
    }
    Ok(found
        .items
        .into_iter()
        .find(|item| item.kind == "app" && comparable(&item.name) == wanted)
        .map(|item| item.id.to_string()))
}

/// Letters and digits only, lowercase and without accents.
fn comparable(title: &str) -> String {
    fold_title(title)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

pub fn reviews(json: &str) -> Result<Reviews, String> {
    #[derive(Deserialize)]
    struct Answer {
        response: Response,
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Response {
        query_summary: Summary,
        reviews: Vec<Item>,
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Summary {
        review_score_desc: String,
        total_positive: u32,
        total_reviews: u32,
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Item {
        author: Author,
        review: String,
        voted_up: bool,
    }
    // The author's id and other details are never read.
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Author {
        playtime_at_review: u32,
        playtime_forever: u32,
    }

    let Answer { response } = serde_json::from_str(json).map_err(|error| error.to_string())?;
    Ok(Reviews {
        summary: response.query_summary.review_score_desc,
        positive: response.query_summary.total_positive,
        total: response.query_summary.total_reviews,
        items: response
            .reviews
            .into_iter()
            .filter_map(|item| {
                let text = shorten(&without_markup(&item.review), REVIEW_LENGTH);
                let minutes = match item.author.playtime_at_review {
                    0 => item.author.playtime_forever,
                    at_review => at_review,
                };
                (!text.is_empty()).then_some(Review {
                    recommended: item.voted_up,
                    text,
                    hours: minutes / 60,
                })
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(fixtures::dir("metadata").join(name)).unwrap()
    }

    #[test]
    fn reads_a_game() {
        let details = details("1000010", &fixture("steam-details.json"))
            .unwrap()
            .unwrap();
        assert_eq!(details.description, "Light the city & find your way home.");
        assert_eq!(details.developers, ["Sample Studio"]);
        assert_eq!(details.genres, ["Adventure", "Indie"]);
        assert_eq!(details.released.as_deref(), Some("18 Apr, 2024"));
        assert!(!details.software);
        // The second movie has no stream WebView2 can play.
        assert_eq!(details.trailers.len(), 1);
        assert!(details.trailers[0].thumbnail.starts_with("https://"));
        assert_eq!(details.photos.len(), 2);
        assert_eq!(
            details.minimum.as_deref(),
            Some("Minimum:\n\nMemory: 2 GB RAM")
        );
        assert_eq!(details.recommended, None);
    }

    #[test]
    fn software_is_not_a_game() {
        let details = details("1000099", &fixture("steam-software.json"))
            .unwrap()
            .unwrap();
        assert!(details.software);
        assert!(details.trailers.is_empty() && details.photos.is_empty());
    }

    #[test]
    fn a_missing_page_is_not_an_error() {
        assert_eq!(details("5", r#"{"5":{"success":false}}"#), Ok(None));
        assert!(details("5", "<!DOCTYPE html>").is_err());
        assert!(details("5", "null").is_err());
    }

    #[test]
    fn search_only_accepts_the_same_name() {
        let found = |title| find_in_search(title, &fixture("steam-search.json")).unwrap();
        assert_eq!(found("PAPER LANTERNS™"), Some("1000010".into()));
        assert_eq!(found("Paper Lantérns"), Some("1000010".into()));
        assert_eq!(found("Paper"), None);
        assert_eq!(found("Paper Lanterns II"), Some("1000011".into()));
        assert_eq!(found("Paper Lanterns III"), None);
        assert_eq!(found("™"), None);
    }

    #[test]
    fn reads_reviews_without_their_authors() {
        let reviews = reviews(&fixture("steam-reviews.json")).unwrap();
        assert_eq!(reviews.summary, "Very Positive");
        assert_eq!((reviews.positive, reviews.total), (90, 100));
        assert_eq!(reviews.items.len(), 2, "the empty one is skipped");
        assert_eq!(reviews.items[0].text, "Lovely game.");
        assert_eq!(reviews.items[0].hours, 2);
        assert!(!reviews.items[1].recommended);
        let saved = serde_json::to_string(&reviews).unwrap();
        assert!(!saved.contains("7656119"), "{saved}");
    }

    #[test]
    fn addresses_are_encoded() {
        assert!(
            search_url("Rock & Roll ü")
                .ends_with("term=Rock%20%26%20Roll%20%C3%BC&l=english&cc=US")
        );
        assert!(reviews_url("620").contains("%7B%22appid%22%3A620%2C"));
    }
}
