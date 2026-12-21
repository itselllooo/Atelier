//! Steam: the install folder is in the registry, `libraryfolders.vdf` lists
//! the libraries, and each game has an `appmanifest_<id>.acf`. Steam also
//! keeps covers, last-played dates and playtime on this PC.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::registry::{self, Root};
use super::vdf::{self, Value};
use super::{Art, FoundGame, Launch, Outcome, Scan, read_text};
use crate::source::Source;

/// Steam's own tools, which Steam lists like games.
const TOOLS: &[&str] = &[
    // Steamworks Common Redistributables
    "228980",
];

/// Steam's install folder, from the registry.
pub fn find() -> Option<PathBuf> {
    registry::text(
        Root::CurrentUser,
        r"Software\Valve\Steam",
        Some("SteamPath"),
    )
    .or_else(|| {
        registry::text(
            Root::LocalMachine,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            Some("InstallPath"),
        )
    })
    .filter(|path| !path.is_empty())
    .map(|path| PathBuf::from(path.replace('/', "\\")))
}

pub fn scan(root: &Path) -> Scan {
    let mut problems = Vec::new();
    if !root.join("steamapps").is_dir() {
        return Scan {
            outcome: Outcome::NotInstalled,
            problems,
        };
    }

    let mut libraries = vec![root.to_path_buf()];
    let list = root.join("steamapps").join("libraryfolders.vdf");
    match read_text(&list)
        .map_err(|error| error.to_string())
        .and_then(|text| library_folders(&text))
    {
        Ok(found) => {
            for library in found {
                if !libraries.iter().any(|known| same_path(known, &library)) {
                    libraries.push(library);
                }
            }
        }
        Err(problem) => problems.push(format!(
            "Steam: {} can't be read: {problem}",
            list.display()
        )),
    }

    let account = account_folder(root);
    let play = account
        .as_deref()
        .map(|account| play_data(account, &mut problems))
        .unwrap_or_default();
    let art = root.join("appcache").join("librarycache");
    let mut games = Vec::new();
    for library in &libraries {
        let apps = library.join("steamapps");
        let Ok(files) = std::fs::read_dir(&apps) else {
            problems.push(format!(
                "Steam: the library {} isn't reachable",
                library.display()
            ));
            continue;
        };
        for file in files.flatten() {
            let name = file.file_name().to_string_lossy().to_ascii_lowercase();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let path = file.path();
            let manifest = match read_text(&path)
                .map_err(|error| error.to_string())
                .and_then(|text| manifest(&text))
            {
                Ok(manifest) => manifest,
                Err(problem) => {
                    problems.push(format!(
                        "Steam: {} can't be read: {problem}",
                        path.display()
                    ));
                    continue;
                }
            };
            if TOOLS.contains(&manifest.appid.as_str()) || !manifest.installed {
                continue;
            }
            let install_dir = apps.join("common").join(&manifest.install_dir);
            if !install_dir.is_dir() {
                problems.push(format!(
                    "Steam: {} is listed, but its folder {} is gone",
                    manifest.name,
                    install_dir.display()
                ));
                continue;
            }
            let (last_played, playtime) = play.get(&manifest.appid).copied().unwrap_or_default();
            games.push(FoundGame {
                achievements: account
                    .as_deref()
                    .and_then(|account| achievements(account, &manifest.appid)),
                art: artwork(&art, &manifest.appid),
                source: Source::Steam,
                launch: Launch::address(format!("steam://rungameid/{}", manifest.appid)),
                source_id: manifest.appid,
                title: manifest.name,
                install_dir: Some(install_dir),
                last_played: manifest.last_played.max(last_played),
                playtime_minutes: playtime,
                size_bytes: manifest.size,
            });
        }
    }

    Scan {
        outcome: Outcome::Found {
            games,
            launcher_missing: !root.join("steam.exe").is_file(),
        },
        problems,
    }
}

/// Library folders, in both the current format and the one before 2021.
pub fn library_folders(text: &str) -> Result<Vec<PathBuf>, String> {
    let root = vdf::parse(text)?;
    let list = root
        .get("libraryfolders")
        .ok_or("no \"libraryfolders\" section")?;
    Ok(list
        .entries()
        .iter()
        .filter(|(key, _)| key.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|(_, value)| match value {
            Value::Text(path) => Some(path.as_str()),
            Value::Section(_) => value.text("path"),
        })
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .collect())
}

#[derive(Debug, PartialEq)]
pub struct Manifest {
    pub appid: String,
    pub name: String,
    pub install_dir: String,
    /// Fully installed, possibly with an update waiting.
    pub installed: bool,
    pub last_played: Option<i64>,
    pub size: Option<u64>,
}

pub fn manifest(text: &str) -> Result<Manifest, String> {
    let root = vdf::parse(text)?;
    let app = root.get("AppState").ok_or("no \"AppState\" section")?;
    let appid = app.text("appid").unwrap_or_default();
    if appid.is_empty() || !appid.bytes().all(|b| b.is_ascii_digit()) {
        return Err("no app id".into());
    }
    let install_dir = app.text("installdir").unwrap_or_default();
    if install_dir.is_empty() {
        return Err("no install folder".into());
    }
    let name = app
        .text("name")
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(install_dir);
    let flags: u32 = app
        .text("StateFlags")
        .and_then(|flags| flags.parse().ok())
        .unwrap_or(0);
    Ok(Manifest {
        appid: appid.to_owned(),
        name: name.trim().to_owned(),
        install_dir: install_dir.to_owned(),
        // Bit 4 means "fully installed".
        installed: flags & 4 != 0,
        last_played: app
            .text("LastPlayed")
            .and_then(|time| time.parse().ok())
            .filter(|&time| time > 0),
        size: app
            .text("SizeOnDisk")
            .and_then(|size| size.parse().ok())
            .filter(|&size| size > 0),
    })
}

type PlayData = HashMap<String, (Option<i64>, Option<u32>)>;

/// Last-played dates and playtime, from an account's `userdata` folder.
fn play_data(account: &Path, problems: &mut Vec<String>) -> PlayData {
    let file = account.join("config").join("localconfig.vdf");
    let Ok(text) = read_text(&file) else {
        return PlayData::new();
    };
    match vdf::parse(&text) {
        Ok(config) => play_data_from(&config),
        Err(problem) => {
            problems.push(format!("Steam: playtime can't be read: {problem}"));
            PlayData::new()
        }
    }
}

pub fn play_data_from(config: &Value) -> PlayData {
    let Some(apps) = config.at(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"])
    else {
        return PlayData::new();
    };
    apps.entries()
        .iter()
        .map(|(appid, app)| {
            let last = app
                .text("LastPlayed")
                .and_then(|time| time.parse().ok())
                .filter(|&time| time > 0);
            let minutes = app.text("Playtime").and_then(|time| time.parse().ok());
            (appid.clone(), (last, minutes))
        })
        .collect()
}

/// Earned and total achievements, from the copy Steam keeps for its library
/// page. `None` for games without any.
fn achievements(account: &Path, appid: &str) -> Option<(u32, u32)> {
    let file = account
        .join("config")
        .join("librarycache")
        .join(format!("{appid}.json"));
    achievements_in(&read_text(&file).ok()?)
}

/// The file is a list of `["name", { "data": … }]` pairs.
pub fn achievements_in(json: &str) -> Option<(u32, u32)> {
    let parts: Vec<(String, serde_json::Value)> = serde_json::from_str(json).ok()?;
    let (_, part) = parts.iter().find(|(name, _)| name == "achievements")?;
    let count = |key: &str| {
        part["data"][key]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
    };
    let total = count("nTotal").filter(|&total| total > 0)?;
    Some((count("nAchieved").unwrap_or(0).min(total), total))
}

/// Where Steam keeps the data of the account used last.
pub fn account_folder(root: &Path) -> Option<PathBuf> {
    recent_account(root).map(|account| root.join("userdata").join(account))
}

/// The number of the account marked "most recent".
fn recent_account(root: &Path) -> Option<String> {
    const FIRST_ACCOUNT: u64 = 76_561_197_960_265_728;
    let from_login = read_text(&root.join("config").join("loginusers.vdf"))
        .ok()
        .and_then(|text| vdf::parse(&text).ok())
        .and_then(|users| {
            let users = users.get("users")?;
            let (id, _) = users
                .entries()
                .iter()
                .find(|(_, user)| user.text("MostRecent") == Some("1"))?;
            let account = id.parse::<u64>().ok()?.checked_sub(FIRST_ACCOUNT)?;
            Some(account.to_string())
        });
    from_login.or_else(|| {
        // With a single account there's nothing to choose.
        let accounts: Vec<String> = std::fs::read_dir(root.join("userdata"))
            .ok()?
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name != "0" && name.bytes().all(|b| b.is_ascii_digit()))
            .collect();
        match accounts.as_slice() {
            [only] => Some(only.clone()),
            _ => None,
        }
    })
}

/// The pictures Steam keeps for an app. Newer versions of Steam put them in a
/// folder per app, sometimes one level deeper.
pub fn artwork(cache: &Path, appid: &str) -> Art {
    let folder = cache.join(appid);
    let cover = find_file(
        &folder,
        &[
            "library_600x900_2x.jpg",
            "library_600x900.jpg",
            "library_capsule_2x.jpg",
            "library_capsule.jpg",
        ],
    )
    .or_else(|| existing(cache.join(format!("{appid}_library_600x900.jpg"))));
    let wide = find_file(
        &folder,
        &[
            "header_2x.jpg",
            "header.jpg",
            "library_header_2x.jpg",
            "library_header.jpg",
        ],
    )
    .or_else(|| existing(cache.join(format!("{appid}_header.jpg"))));
    let hero = find_file(&folder, &["library_hero_2x.jpg", "library_hero.jpg"])
        .or_else(|| existing(cache.join(format!("{appid}_library_hero.jpg"))));
    let logo = find_file(&folder, &["logo_2x.png", "logo.png"])
        .or_else(|| existing(cache.join(format!("{appid}_logo.png"))));
    Art {
        cover,
        wide,
        hero,
        logo,
    }
}

fn find_file(folder: &Path, names: &[&str]) -> Option<PathBuf> {
    let inside = |dir: &Path| {
        names
            .iter()
            .map(|name| dir.join(name))
            .find(|file| file.is_file())
    };
    inside(folder).or_else(|| {
        std::fs::read_dir(folder)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .find_map(|dir| inside(&dir))
    })
}

fn existing(path: PathBuf) -> Option<PathBuf> {
    path.is_file().then_some(path)
}

fn same_path(a: &Path, b: &Path) -> bool {
    let clean = |path: &Path| {
        path.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    clean(a) == clean(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures::{self, Temp};

    fn fixture(name: &str) -> String {
        read_text(&fixtures::dir("steam").join(name)).unwrap()
    }

    #[test]
    fn reads_both_library_list_formats() {
        assert_eq!(
            library_folders(&fixture("libraryfolders.vdf")).unwrap(),
            [
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\Игры\SteamLibrary"),
                PathBuf::from(r"E:\Unplugged\SteamLibrary"),
            ]
        );
        assert_eq!(
            library_folders(&fixture("libraryfolders-2020.vdf")).unwrap(),
            [PathBuf::from(r"D:\Games\Steam")]
        );
    }

    #[test]
    fn reads_a_manifest() {
        assert_eq!(
            manifest(&fixture("steamapps/appmanifest_1000010.acf")).unwrap(),
            Manifest {
                appid: "1000010".into(),
                name: "Paper Lanterns".into(),
                install_dir: "Paper Lanterns".into(),
                installed: true,
                last_played: Some(1_765_000_000),
                size: Some(4_200_000_000),
            }
        );
        let unfinished = manifest(&fixture("steamapps/appmanifest_1000030.acf")).unwrap();
        assert!(!unfinished.installed);
        assert!(manifest(&fixture("steamapps/appmanifest_1000040.acf")).is_err());
    }

    #[test]
    fn reads_playtime() {
        let config = vdf::parse(&fixture("localconfig.vdf")).unwrap();
        let play = play_data_from(&config);
        assert_eq!(play["1000010"], (Some(1_765_100_000), Some(11_160)));
        assert_eq!(play["1000020"], (None, Some(45)));
    }

    /// Builds a Steam folder from the fixtures, with a second library in a
    /// folder with a non-English name and a third on a drive that isn't there.
    fn fake_steam(temp: &Temp) -> PathBuf {
        let root = temp.0.join("Steam");
        let second = temp.0.join("Библиотека");
        let apps = root.join("steamapps");
        std::fs::create_dir_all(apps.join("common")).unwrap();
        std::fs::create_dir_all(second.join("steamapps").join("common").join("ゲーム")).unwrap();
        for file in std::fs::read_dir(fixtures::dir("steam").join("steamapps"))
            .unwrap()
            .flatten()
        {
            std::fs::copy(file.path(), apps.join(file.file_name())).unwrap();
        }
        std::fs::rename(
            apps.join("appmanifest_1000020.acf"),
            second.join("steamapps").join("appmanifest_1000020.acf"),
        )
        .unwrap();
        for dir in ["Paper Lanterns", "Steamworks Shared"] {
            std::fs::create_dir_all(apps.join("common").join(dir)).unwrap();
        }
        let escape = |path: &Path| path.display().to_string().replace('\\', "\\\\");
        let list = format!(
            "\"libraryfolders\"\n{{\n\"0\" {{ \"path\" \"{}\" }}\n\"1\" {{ \"path\" \"{}\" }}\n\"2\" {{ \"path\" \"Z:\\\\Not here\" }}\n}}\n",
            escape(&root),
            escape(&second),
        );
        std::fs::write(apps.join("libraryfolders.vdf"), list).unwrap();
        std::fs::write(root.join("steam.exe"), b"").unwrap();

        let config = root.join("userdata").join("12345").join("config");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::copy(
            fixtures::dir("steam").join("localconfig.vdf"),
            config.join("localconfig.vdf"),
        )
        .unwrap();
        let art = root.join("appcache").join("librarycache").join("1000010");
        std::fs::create_dir_all(art.join("4f1c")).unwrap();
        std::fs::write(art.join("library_600x900.jpg"), b"").unwrap();
        std::fs::write(art.join("4f1c").join("library_header.jpg"), b"").unwrap();
        std::fs::write(art.join("logo.png"), b"").unwrap();
        std::fs::create_dir_all(config.join("librarycache")).unwrap();
        std::fs::copy(
            fixtures::dir("steam").join("librarycache-1000010.json"),
            config.join("librarycache").join("1000010.json"),
        )
        .unwrap();
        root
    }

    #[test]
    fn finds_installed_games_and_skips_the_rest() {
        let temp = Temp::new("steam");
        let root = fake_steam(&temp);
        let scan = scan(&root);
        let Outcome::Found {
            mut games,
            launcher_missing,
        } = scan.outcome
        else {
            panic!("Steam should be found");
        };
        assert!(!launcher_missing);
        games.sort_by(|a, b| a.source_id.cmp(&b.source_id));
        let ids: Vec<_> = games.iter().map(|game| game.source_id.as_str()).collect();
        // 228980 is a tool, 1000030 isn't fully installed, 1000040 is broken,
        // and 1000050's folder was moved.
        assert_eq!(ids, ["1000010", "1000020"]);

        let lanterns = &games[0];
        assert_eq!(lanterns.title, "Paper Lanterns");
        assert_eq!(lanterns.launch.target, "steam://rungameid/1000010");
        assert_eq!(lanterns.playtime_minutes, Some(11_160));
        assert_eq!(lanterns.last_played, Some(1_765_100_000));
        assert!(
            lanterns
                .art
                .cover
                .as_ref()
                .unwrap()
                .ends_with("library_600x900.jpg")
        );
        assert!(
            lanterns
                .art
                .wide
                .as_ref()
                .unwrap()
                .ends_with(r"4f1c\library_header.jpg")
        );

        let japanese = &games[1];
        assert_eq!(japanese.title, "潮の音 Tidewater");
        assert!(japanese.install_dir.as_ref().unwrap().ends_with("ゲーム"));
        assert_eq!(japanese.art, Art::default());
        assert_eq!(japanese.achievements, None);
        assert_eq!(lanterns.achievements, Some((31, 42)));
        assert!(lanterns.art.logo.is_some() && lanterns.art.hero.is_none());

        let problems = scan.problems.join("\n");
        assert!(problems.contains("appmanifest_1000040.acf"), "{problems}");
        assert!(problems.contains("Kitbash Racer"), "{problems}");
        assert!(problems.contains("Not here"), "{problems}");
    }

    #[test]
    fn games_without_achievements_have_no_count() {
        assert_eq!(
            achievements_in(r#"[["achievements",{"data":{"nAchieved":0,"nTotal":0}}]]"#),
            None
        );
        assert_eq!(achievements_in(r#"[["news",{}]]"#), None);
        assert_eq!(achievements_in("{broken"), None);
    }

    #[test]
    fn notices_a_missing_steam_program() {
        let temp = Temp::new("steam-gone");
        let root = fake_steam(&temp);
        std::fs::remove_file(root.join("steam.exe")).unwrap();
        assert!(matches!(
            scan(&root).outcome,
            Outcome::Found {
                launcher_missing: true,
                ..
            }
        ));
    }

    #[test]
    fn a_missing_folder_means_not_installed() {
        let temp = Temp::new("steam-none");
        assert!(matches!(
            scan(&temp.0.join("Steam")).outcome,
            Outcome::NotInstalled
        ));
    }
}
