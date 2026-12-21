//! Epic's new launcher keeps a catalog on the PC with each game's text and
//! links to its official artwork.

use std::path::PathBuf;

use serde_json::Value;

use super::{ArtLinks, Details, plain_text};

pub fn catalog_file() -> Option<PathBuf> {
    let data = std::env::var_os("LOCALAPPDATA").filter(|dir| !dir.is_empty())?;
    Some(PathBuf::from(data).join(r"com.epicgames.eglv2\cache\prod\catalog-cache.json"))
}

/// The catalog id in an address like
/// `com.epicgames.launcher://apps/<namespace>%3A<item>%3A<app>?action=launch`.
pub fn item_in_address(address: &str) -> Option<&str> {
    let ids = address.split_once("://apps/")?.1.split('?').next()?;
    let mut ids = ids.split("%3A");
    ids.next()?;
    ids.next().filter(|item| !item.is_empty())
}

/// What the catalog says about an item, or `None` if it isn't in there.
pub fn details(item: &str, catalog: &str) -> Result<Option<Details>, String> {
    let catalog: Value = serde_json::from_str(catalog).map_err(|error| error.to_string())?;
    let Some(found) = find(&catalog, item) else {
        return Ok(None);
    };
    let picture = |kinds: &[&str]| -> Vec<String> {
        let pictures = found["keyImages"].as_array();
        kinds
            .iter()
            .filter_map(|kind| {
                pictures?
                    .iter()
                    .find(|picture| picture["type"] == *kind)?
                    .get("url")?
                    .as_str()
            })
            .filter(|url| url.starts_with("https://"))
            .map(str::to_owned)
            .collect()
    };
    let text = |key: &str| {
        found[key]
            .as_str()
            .map(plain_text)
            .filter(|text| !text.is_empty())
    };
    // Epic often repeats the title as the description. Its longDescription can
    // be about something else: Fortnite's is about the mobile version.
    let title = text("title");
    let description = text("description")
        .filter(|description| Some(description) != title.as_ref())
        .unwrap_or_default();
    Ok(Some(Details {
        description,
        developers: text("developer").into_iter().collect(),
        art: ArtLinks {
            cover: picture(&["DieselGameBoxTall", "OfferImageTall"]),
            wide: picture(&["DieselGameBox", "OfferImageWide"]),
            hero: picture(&["DieselGameBoxWide", "DieselGameBox", "OfferImageWide"]),
        },
        ..Details::default()
    }))
}

/// Looks for the entry with this id and pictures, wherever the catalog nests
/// it.
fn find<'a>(value: &'a Value, item: &str) -> Option<&'a Value> {
    match value {
        Value::Object(fields) => {
            if fields.get("id").is_some_and(|id| id == item) && fields.contains_key("keyImages") {
                return Some(value);
            }
            fields.values().find_map(|value| find(value, item))
        }
        Value::Array(values) => values.iter().find_map(|value| find(value, item)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures;

    #[test]
    fn finds_the_item_id_in_the_start_address() {
        assert_eq!(
            item_in_address(
                "com.epicgames.launcher://apps/kit%3Aitem01%3AKestrel?action=launch&silent=true"
            ),
            Some("item01")
        );
        assert_eq!(item_in_address("steam://rungameid/5"), None);
    }

    #[test]
    fn reads_text_and_artwork_links() {
        let catalog =
            std::fs::read_to_string(fixtures::dir("metadata").join("epic-catalog.json")).unwrap();
        let details = details("item01", &catalog).unwrap().unwrap();
        assert_eq!(details.developers, ["Sample Studio"]);
        assert_eq!(details.description, "", "it only repeats the title");
        assert_eq!(
            details.art.cover,
            ["https://cdn1.epicgames.com/item/tall.jpg"]
        );
        assert_eq!(
            details.art.wide,
            ["https://cdn1.epicgames.com/item/box.jpg"]
        );
        assert!(super::details("nothing", &catalog).unwrap().is_none());
    }
}
