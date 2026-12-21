//! The user's own screenshots of a game: Steam keeps them per game, Xbox Game
//! Bar puts everything in one folder. Atelier only reads them.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::detect::registry::{self, Root};
use crate::library::{artwork_key, fold_title};

#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub file: PathBuf,
    /// Unix seconds.
    pub taken_at: i64,
    /// Names the file without giving away its path. Changes with the file.
    pub key: String,
}

/// Game Bar saves a screenshot a moment after the key was pressed.
const SAVING: i64 = 10;

/// The pictures Steam's own screenshot key made, for one account.
pub fn steam(account: &Path, appid: &str) -> Vec<Shot> {
    let folder = account
        .join("760")
        .join("remote")
        .join(appid)
        .join("screenshots");
    pictures(&folder)
}

/// Where Game Bar saves, also if the user moved it.
pub fn game_bar_folder() -> Option<PathBuf> {
    const FOLDERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    const CAPTURES: &str = "{EDC0FE71-98D8-4F4A-B920-C8DC133CB165}";
    let folder = |name| registry::text(Root::CurrentUser, FOLDERS, Some(name)).map(PathBuf::from);
    folder(CAPTURES)
        .or_else(|| folder("My Video").map(|videos| videos.join("Captures")))
        .filter(|folder| folder.is_dir())
}

/// Game Bar's screenshots of one game: taken while it was played, or named
/// after it. Game Bar names files after the window's title and the time.
pub fn game_bar(folder: &Path, title: &str, played: &[(i64, i64)]) -> Vec<Shot> {
    let title = words(title);
    pictures(folder)
        .into_iter()
        .filter(|shot| {
            played
                .iter()
                .any(|(start, end)| (*start..=end + SAVING).contains(&shot.taken_at))
                || shot
                    .file
                    .file_stem()
                    .is_some_and(|name| is_named_after(&words(&name.to_string_lossy()), &title))
        })
        .collect()
}

/// The newest first.
pub fn sort(shots: &mut [Shot]) {
    shots.sort_by(|a, b| {
        b.taken_at
            .cmp(&a.taken_at)
            .then_with(|| b.file.cmp(&a.file))
    });
}

fn pictures(folder: &Path) -> Vec<Shot> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let file = entry.path();
            let extension = file.extension()?.to_string_lossy().to_lowercase();
            let meta = entry.metadata().ok()?;
            if !meta.is_file() || !["png", "jpg", "jpeg"].contains(&extension.as_str()) {
                return None;
            }
            let taken_at = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
            Some(Shot {
                key: artwork_key(&file.display().to_string()),
                taken_at: taken_at.as_secs() as i64,
                file,
            })
        })
        .collect()
}

/// Lowercase words and numbers, without accents, ™ or punctuation.
fn words(text: &str) -> Vec<String> {
    fold_title(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The title, then a date and a time: exactly six numbers, in whatever order
/// this Windows writes them. So "Portal 2 …" isn't a screenshot of "Portal".
fn is_named_after(name: &[String], title: &[String]) -> bool {
    let Some(rest) = name.strip_prefix(title).filter(|_| !title.is_empty()) else {
        return false;
    };
    rest.iter()
        .take_while(|word| word.bytes().all(|b| b.is_ascii_digit()))
        .count()
        == 6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures::Temp;
    use std::time::{Duration, SystemTime};

    fn save(folder: &Path, name: &str, taken_at: u64) {
        std::fs::create_dir_all(folder).unwrap();
        let file = std::fs::File::create(folder.join(name)).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(taken_at))
            .unwrap();
    }

    fn names(mut shots: Vec<Shot>) -> Vec<String> {
        sort(&mut shots);
        shots
            .iter()
            .map(|shot| shot.file.file_name().unwrap().to_string_lossy().into())
            .collect()
    }

    #[test]
    fn steam_screenshots_come_newest_first_without_thumbnails() {
        let temp = Temp::new("steam-shots");
        let folder = temp.0.join(r"760\remote\620\screenshots");
        save(&folder, "20261201172920_1.jpg", 100);
        save(&folder, "20261201172938_1.jpg", 300);
        save(&folder, "20261201172938_2.jpg", 300);
        save(&folder.join("thumbnails"), "20261201172920_1.jpg", 100);
        save(&folder, "notes.txt", 400);
        assert_eq!(
            names(steam(&temp.0, "620")),
            [
                "20261201172938_2.jpg",
                "20261201172938_1.jpg",
                "20261201172920_1.jpg"
            ]
        );
        assert_eq!(steam(&temp.0, "621"), []);
    }

    #[test]
    fn game_bar_screenshots_match_by_time_or_by_name() {
        let temp = Temp::new("game-bar");
        save(&temp.0, "Älva  21_12_2026 20_15_10.png", 50);
        save(&temp.0, "Älva 2 21_12_2026 20_15_10.png", 60);
        save(&temp.0, "Otra ventana 21_12_2026 21_00_00.png", 1_005);
        save(&temp.0, "Älva 21_12_2026 20_15_10.mp4", 1_006);
        save(&temp.0, "Escritorio 21_12_2026 22_00_00.png", 9_000);
        let shots = game_bar(&temp.0, "Älva™", &[(900, 1_000)]);
        assert_eq!(
            names(shots),
            [
                "Otra ventana 21_12_2026 21_00_00.png",
                "Älva  21_12_2026 20_15_10.png"
            ]
        );
        assert_eq!(
            names(game_bar(&temp.0, "Älva 2", &[])),
            ["Älva 2 21_12_2026 20_15_10.png"]
        );
        assert_eq!(game_bar(&temp.0, "™", &[]), []);
        assert_eq!(game_bar(&temp.0.join("gone"), "Älva", &[]), []);
    }

    #[test]
    fn american_times_work_too() {
        let shot = words("Portal 2 12_21_2026 8_15_10 PM");
        assert!(is_named_after(&shot, &words("Portal 2")));
        assert!(!is_named_after(&shot, &words("Portal")));
    }
}
