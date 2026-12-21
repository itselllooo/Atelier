//! Epic Games. There are two launchers in use:
//!
//! - The original one writes a JSON `.item` file per installed app in
//!   `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests`.
//! - The one that replaced it (December 2026) installs per user and doesn't
//!   use that folder. It registers each game with Windows as an installed app,
//!   and keeps a list in `%LOCALAPPDATA%\com.epicgames.eglv2`.
//!
//! All of them are read, because a PC can have either.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::registry::{self, Root};
use super::{Art, FoundGame, Launch, Outcome, Scan, read_text};
use crate::source::Source;

pub fn manifests_dir() -> Option<PathBuf> {
    let data = std::env::var_os("ProgramData").filter(|dir| !dir.is_empty())?;
    Some(PathBuf::from(data).join(r"Epic\EpicGamesLauncher\Data\Manifests"))
}

/// One of the new launcher's own files. Never the ones in its `auth` folder.
fn launcher_file(name: &str) -> Option<PathBuf> {
    let data = std::env::var_os("LOCALAPPDATA").filter(|dir| !dir.is_empty())?;
    Some(PathBuf::from(data).join("com.epicgames.eglv2").join(name))
}

/// A game the new launcher registered with Windows' list of installed apps.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Registered {
    pub name: String,
    pub folder: String,
    /// `namespace:item:app`, what Epic's address needs to start it.
    pub app_id: String,
}

pub fn read_registered() -> Vec<Registered> {
    const APPS: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const APPS_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    [
        (Root::CurrentUser, APPS),
        (Root::LocalMachine, APPS),
        (Root::LocalMachine, APPS_32),
    ]
    .into_iter()
    .flat_map(|(root, apps)| {
        registry::subkeys(root, apps)
            .unwrap_or_default()
            .into_iter()
            .filter(|key| key.starts_with("EpicGames-"))
            .map(move |key| {
                let key = format!(r"{apps}\{key}");
                let value = |name| registry::text(root, &key, Some(name)).unwrap_or_default();
                Registered {
                    name: value("DisplayName"),
                    folder: value("InstallLocation"),
                    app_id: value("EpicAppId"),
                }
            })
    })
    .collect()
}

/// One line of the new launcher's install list. It's a log: a later line for
/// the same install replaces the earlier one.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Install {
    installation_id: String,
    /// False while downloading, and also while an installed game updates.
    complete: bool,
    dir: String,
    namespace: String,
    item_id: String,
    artifact_id: String,
    launch_executable: String,
}

/// When each game was last started, by app name, from the new launcher's
/// `last-played.json`: `{ "<account>": { "<namespace>:<item>:<app>": "<time>" } }`.
/// With several accounts, the latest counts.
fn read_last_played(file: &Path) -> HashMap<String, i64> {
    type Times = HashMap<String, HashMap<String, String>>;
    let accounts: Times = read_text(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut latest = HashMap::new();
    for (id, time) in accounts.into_values().flatten() {
        if let (Some(app), Some(time)) = (id.rsplit(':').next(), unix_time(&time)) {
            let known = latest.entry(app.to_owned()).or_insert(time);
            *known = time.max(*known);
        }
    }
    latest
}

/// Where the new launcher keeps the hours it counted, for the account used
/// last.
fn playtime_file() -> Option<PathBuf> {
    std::fs::read_dir(launcher_file(r"cache\prod\account")?)
        .ok()?
        .flatten()
        .map(|account| account.path().join("playtime-cache.json"))
        .filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file)))
        .max()
        .map(|(_, file)| file)
}

/// Minutes played by app name. Epic writes seconds.
fn read_playtime(file: &Path) -> HashMap<String, u32> {
    #[derive(Default, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Entry {
        artifact_id: String,
        total_time: u64,
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Playtime {
        items: Vec<Entry>,
    }
    read_text(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Playtime>(&text).ok())
        .unwrap_or_default()
        .items
        .into_iter()
        .filter_map(|entry| {
            let minutes = u32::try_from(entry.total_time / 60).ok()?;
            (minutes > 0).then_some((entry.artifact_id, minutes))
        })
        .collect()
}

/// Seconds since 1970 for a time like `2026-12-17T16:13:07.82+00:00`. Epic
/// always writes UTC.
fn unix_time(text: &str) -> Option<i64> {
    let (date, time) = text.split_once('T')?;
    let mut date = date.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let mut time = time
        .get(..8)?
        .split(':')
        .map(|part| part.parse::<i64>().ok());
    let (hour, minute, second) = (time.next()??, time.next()??, time.next()??);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days since 1970-01-01 (Howard Hinnant's algorithm).
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

fn read_installs(file: &Path, problems: &mut Vec<String>) -> Vec<Install> {
    let Ok(text) = read_text(file) else {
        return Vec::new();
    };
    let mut latest: HashMap<String, Install> = HashMap::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Install>(line) {
            // The first line is a header without an install.
            Ok(install) if install.installation_id.is_empty() => {}
            Ok(install) => {
                latest.insert(install.installation_id.clone(), install);
            }
            Err(problem) => problems.push(format!(
                "Epic: line {} of {} can't be read: {problem}",
                index + 1,
                file.display()
            )),
        }
    }
    latest.into_values().collect()
}

/// Whether the Epic Games Launcher can still start games: Windows knows its
/// address scheme, and the program behind it exists.
pub fn launcher_installed() -> bool {
    registry::text(
        Root::ClassesRoot,
        r"com.epicgames.launcher\shell\open\command",
        None,
    )
    .and_then(|command| program_in(&command))
    .is_some_and(|program| program.is_file())
}

/// The program at the start of a command like `"C:\…\Launcher.exe" %1`.
fn program_in(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let program = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => {
            let end = command.to_ascii_lowercase().find(".exe")? + 4;
            &command[..end]
        }
    };
    Some(PathBuf::from(program))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Item {
    pub display_name: String,
    pub install_location: String,
    pub app_name: String,
    pub catalog_namespace: String,
    pub catalog_item_id: String,
    pub main_game_app_name: String,
    pub app_categories: Vec<String>,
    pub install_size: u64,
    #[serde(rename = "bIsIncompleteInstall")]
    pub incomplete: bool,
}

impl Item {
    /// Only finished installs of games: no add-ons, no Unreal Engine.
    fn is_game(&self) -> bool {
        !self.incomplete
            && (self.main_game_app_name.is_empty() || self.main_game_app_name == self.app_name)
            && (self.app_categories.is_empty()
                || self
                    .app_categories
                    .iter()
                    .any(|category| category == "games"))
    }
}

fn game(ids: [&str; 3], title: &str, folder: PathBuf, size_bytes: Option<u64>) -> FoundGame {
    let [namespace, item, app] = ids;
    FoundGame {
        source: Source::Epic,
        launch: Launch::address(format!(
            "com.epicgames.launcher://apps/{namespace}%3A{item}%3A{app}?action=launch&silent=true"
        )),
        source_id: app.to_owned(),
        title: title.trim().to_owned(),
        install_dir: Some(folder),
        last_played: None,
        playtime_minutes: None,
        size_bytes,
        achievements: None,
        art: Art::default(),
    }
}

/// Where Epic's launchers keep what they installed.
#[derive(Debug, Default)]
pub struct Places {
    pub manifests: Option<PathBuf>,
    pub installs: Option<PathBuf>,
    pub last_played: Option<PathBuf>,
    pub playtime: Option<PathBuf>,
    pub registered: Vec<Registered>,
    pub launcher_installed: bool,
}

impl Places {
    /// The real places on this PC.
    pub fn on_this_pc() -> Self {
        Self {
            manifests: manifests_dir(),
            installs: launcher_file("installations.jsonl"),
            last_played: launcher_file("last-played.json"),
            playtime: playtime_file(),
            registered: read_registered(),
            launcher_installed: launcher_installed(),
        }
    }
}

pub fn scan(places: &Places) -> Scan {
    let mut problems = Vec::new();
    let mut games: Vec<FoundGame> = Vec::new();
    let mut add = |found: FoundGame| {
        let known = games
            .iter()
            .any(|game| game.source_id.eq_ignore_ascii_case(&found.source_id));
        if !known {
            games.push(found);
        }
    };

    if let Some(folder) = &places.manifests {
        read_manifests(folder, &mut problems)
            .into_iter()
            .for_each(&mut add);
    }

    for entry in &places.registered {
        let ids: Vec<&str> = entry.app_id.split(':').collect();
        let &[namespace, item, app] = ids.as_slice() else {
            problems.push(format!("Epic: {} has no usable id", entry.name));
            continue;
        };
        if is_engine(app) {
            continue;
        }
        let folder = PathBuf::from(&entry.folder);
        if entry.name.trim().is_empty() || entry.folder.is_empty() || !folder.is_dir() {
            problems.push(format!(
                "Epic: {} is listed, but its folder {} is gone",
                entry.name, entry.folder
            ));
            continue;
        }
        add(game([namespace, item, app], &entry.name, folder, None));
    }

    // Only for games Windows wasn't told about. The list has no names, so
    // these take their folder's.
    if let Some(file) = &places.installs {
        for install in read_installs(file, &mut problems) {
            let folder = PathBuf::from(&install.dir);
            let program = folder.join(&install.launch_executable);
            if !install.complete
                || install.artifact_id.is_empty()
                || install.launch_executable.is_empty()
                || is_engine(&install.artifact_id)
                || !program.is_file()
            {
                continue;
            }
            let Some(name) = folder
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
            else {
                continue;
            };
            let ids = [
                install.namespace.as_str(),
                install.item_id.as_str(),
                install.artifact_id.as_str(),
            ];
            add(game(ids, &name, folder, None));
        }
    }

    if let Some(file) = &places.last_played {
        let times = read_last_played(file);
        for game in &mut games {
            game.last_played = times.get(&game.source_id).copied();
        }
    }
    if let Some(file) = &places.playtime {
        let minutes = read_playtime(file);
        for game in &mut games {
            game.playtime_minutes = minutes.get(&game.source_id).copied();
        }
    }

    Scan {
        outcome: if games.is_empty() && !places.launcher_installed {
            Outcome::NotInstalled
        } else {
            Outcome::Found {
                games,
                launcher_missing: !places.launcher_installed,
            }
        },
        problems,
    }
}

/// Unreal Engine is installed like a game, as `UE_5.6`.
fn is_engine(app: &str) -> bool {
    app.starts_with("UE_")
}

/// The original launcher's `.item` files.
fn read_manifests(folder: &Path, problems: &mut Vec<String>) -> Vec<FoundGame> {
    let Ok(files) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut games = Vec::new();
    for file in files.flatten() {
        let path = file.path();
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("item"))
        {
            continue;
        }
        let item: Item = match read_text(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))
        {
            Ok(item) => item,
            Err(problem) => {
                problems.push(format!("Epic: {} can't be read: {problem}", path.display()));
                continue;
            }
        };
        if !item.is_game() {
            continue;
        }
        if item.app_name.is_empty() || item.display_name.trim().is_empty() {
            problems.push(format!("Epic: {} has no name or id", path.display()));
            continue;
        }
        let install_dir = PathBuf::from(&item.install_location);
        if item.install_location.is_empty() || !install_dir.is_dir() {
            problems.push(format!(
                "Epic: {} is listed, but its folder {} is gone",
                item.display_name, item.install_location
            ));
            continue;
        }
        games.push(game(
            [
                &item.catalog_namespace,
                &item.catalog_item_id,
                &item.app_name,
            ],
            &item.display_name,
            install_dir,
            (item.install_size > 0).then_some(item.install_size),
        ));
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures::{self, Temp};

    /// Copies the fixtures, pointing their install folders into `temp`.
    fn fake_epic(temp: &Temp) -> PathBuf {
        let manifests = temp.0.join("Manifests");
        std::fs::create_dir_all(&manifests).unwrap();
        let root = temp.0.display().to_string().replace('\\', "\\\\");
        for file in std::fs::read_dir(fixtures::dir("epic")).unwrap().flatten() {
            let text = read_text(&file.path()).unwrap().replace("%ROOT%", &root);
            std::fs::write(manifests.join(file.file_name()), text).unwrap();
        }
        for game in [
            "Kitbash Racer",
            "Kitbash Racer Soundtrack",
            "UE_5.6",
            "Half Finished",
        ] {
            std::fs::create_dir_all(temp.0.join(game)).unwrap();
        }
        manifests
    }

    #[test]
    fn finds_games_and_skips_add_ons_engines_and_broken_files() {
        let temp = Temp::new("epic");
        let scan = scan(&Places {
            manifests: Some(fake_epic(&temp)),
            launcher_installed: true,
            ..Places::default()
        });
        let Outcome::Found {
            games,
            launcher_missing,
        } = scan.outcome
        else {
            panic!("Epic should be found");
        };
        assert!(!launcher_missing);
        assert_eq!(games.len(), 1, "{games:?}");
        let game = &games[0];
        assert_eq!(game.title, "Kitbash Racer");
        assert_eq!(game.source_id, "Kestrel");
        assert_eq!(
            game.launch.target,
            "com.epicgames.launcher://apps/ns01%3Aitem01%3AKestrel?action=launch&silent=true"
        );
        let problems = scan.problems.join("\n");
        assert!(problems.contains("broken.item"), "{problems}");
        assert!(problems.contains("Moved Away"), "{problems}");
    }

    #[test]
    fn keeps_games_when_the_launcher_is_gone() {
        let temp = Temp::new("epic-gone");
        let scan = scan(&Places {
            manifests: Some(fake_epic(&temp)),
            ..Places::default()
        });
        assert!(matches!(
            scan.outcome,
            Outcome::Found { launcher_missing: true, ref games } if games.len() == 1
        ));
    }

    #[test]
    fn without_manifests_or_launcher_epic_is_not_installed() {
        assert!(matches!(
            scan(&Places::default()).outcome,
            Outcome::NotInstalled
        ));
        let launcher_only = Places {
            launcher_installed: true,
            ..Places::default()
        };
        assert!(matches!(
            scan(&launcher_only).outcome,
            Outcome::Found { ref games, .. } if games.is_empty()
        ));
    }

    /// What the launcher from December 2026 leaves on a PC.
    fn fake_new_epic(temp: &Temp) -> Places {
        let root = temp.0.display().to_string().replace('\\', "\\\\");
        let fixture = |name: &str| {
            read_text(&fixtures::dir("epic-new").join(name))
                .unwrap()
                .replace("%ROOT%", &root)
        };
        for folder in ["Kitbash Racer", "Orchard", "Leftover", "Half Finished"] {
            std::fs::create_dir_all(temp.0.join(folder)).unwrap();
        }
        for program in ["Kitbash Racer/Racer.exe", "Orchard/Orchard.exe"] {
            std::fs::write(temp.0.join(program), b"").unwrap();
        }
        let installs = temp.0.join("installations.jsonl");
        std::fs::write(&installs, fixture("installations.jsonl")).unwrap();
        Places {
            // The new launcher doesn't create this folder.
            manifests: Some(temp.0.join("No manifests here")),
            installs: Some(installs),
            last_played: Some(fixtures::dir("epic-new").join("last-played.json")),
            playtime: Some(fixtures::dir("epic-new").join("playtime-cache.json")),
            registered: serde_json::from_str(&fixture("registered.json")).unwrap(),
            launcher_installed: true,
        }
    }

    #[test]
    fn finds_games_from_the_new_launcher() {
        let temp = Temp::new("epic-new");
        let scan = scan(&fake_new_epic(&temp));
        let Outcome::Found { mut games, .. } = scan.outcome else {
            panic!("Epic should be found");
        };
        games.sort_by(|a, b| a.title.cmp(&b.title));
        let titles: Vec<_> = games.iter().map(|game| game.title.as_str()).collect();
        // Kitbash Racer is registered, and still listed while it updates.
        // Orchard is only in the install list. Leftover is an empty folder,
        // Half Finished is downloading, and the engine isn't a game.
        assert_eq!(titles, ["Kitbash Racer™", "Orchard"]);
        assert_eq!(
            games[0].launch.target,
            "com.epicgames.launcher://apps/kit%3Aitem01%3AKestrel?action=launch&silent=true"
        );
        assert_eq!(games[0].last_played, Some(1_797_523_987));
        assert_eq!(games[1].last_played, None);
        assert_eq!(games[0].playtime_minutes, Some(20_653));
        assert_eq!(games[1].playtime_minutes, None);
        let problems = scan.problems.join("\n");
        assert!(problems.contains("Moved Away"), "{problems}");
        assert!(problems.contains("line 8"), "{problems}");
    }

    #[test]
    fn reads_epics_times() {
        assert_eq!(unix_time("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix_time("2000-02-29T12:00:01.5+00:00"), Some(951_825_601));
        assert_eq!(unix_time("yesterday"), None);
        assert_eq!(unix_time("2026-13-01T00:00:00Z"), None);
        assert_eq!(unix_time("2026-12-01Tü"), None);
    }

    #[test]
    fn a_game_in_both_launchers_is_listed_once() {
        let temp = Temp::new("epic-both");
        let mut places = fake_new_epic(&temp);
        places.manifests = Some(fake_epic(&temp));
        let Outcome::Found { games, .. } = scan(&places).outcome else {
            panic!("Epic should be found");
        };
        let racers = games.iter().filter(|game| game.source_id == "Kestrel");
        assert_eq!(racers.count(), 1);
    }

    #[test]
    fn finds_the_program_in_a_command() {
        assert_eq!(
            program_in(
                r#""C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win32\EpicGamesLauncher.exe" %1"#
            ),
            Some(PathBuf::from(
                r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win32\EpicGamesLauncher.exe"
            ))
        );
        assert_eq!(
            program_in(r"C:\Epic\Launcher.EXE -url %1"),
            Some(PathBuf::from(r"C:\Epic\Launcher.EXE"))
        );
    }
}
