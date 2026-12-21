//! GOG: GOG games, with or without GOG Galaxy, register themselves under
//! `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\<id>`.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::registry::{self, Root};
use super::{FoundGame, Launch, Outcome, Scan};
use crate::source::Source;

const GAMES_KEY: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games";

/// One game's registry values.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub exe: String,
    pub path: String,
    pub working_dir: String,
    pub launch_param: String,
    /// Set for add-ons: the id of the game they belong to.
    pub depends_on: String,
}

/// `None` if GOG never installed anything on this PC.
pub fn read_registry() -> Option<Vec<Entry>> {
    let ids = registry::subkeys(Root::LocalMachine, GAMES_KEY)?;
    Some(
        ids.into_iter()
            .map(|id| {
                let key = format!(r"{GAMES_KEY}\{id}");
                let value =
                    |name| registry::text(Root::LocalMachine, &key, Some(name)).unwrap_or_default();
                let game_id = value("gameID");
                Entry {
                    name: value("gameName"),
                    exe: value("exe"),
                    path: value("path"),
                    working_dir: value("workingDir"),
                    launch_param: value("launchParam"),
                    depends_on: value("dependsOn"),
                    id: if game_id.is_empty() { id } else { game_id },
                }
            })
            .collect(),
    )
}

/// GOG Galaxy's program, if it's installed.
pub fn galaxy() -> Option<PathBuf> {
    let folder = registry::text(
        Root::LocalMachine,
        r"SOFTWARE\WOW6432Node\GOG.com\GalaxyClient\paths",
        Some("client"),
    )?;
    let program = Path::new(&folder).join("GalaxyClient.exe");
    program.is_file().then_some(program)
}

pub fn scan(entries: Option<Vec<Entry>>, galaxy: Option<&Path>) -> Scan {
    let mut problems = Vec::new();
    let Some(entries) = entries else {
        return Scan {
            outcome: Outcome::NotInstalled,
            problems,
        };
    };
    let mut games = Vec::new();
    for entry in entries {
        if !entry.depends_on.trim().is_empty() {
            continue;
        }
        if entry.name.trim().is_empty() || entry.path.is_empty() {
            problems.push(format!("GOG: game {} has no name or folder", entry.id));
            continue;
        }
        let folder = PathBuf::from(&entry.path);
        if !folder.is_dir() || !Path::new(&entry.exe).is_file() {
            problems.push(format!(
                "GOG: {} is listed, but {} is gone",
                entry.name, entry.exe
            ));
            continue;
        }
        // Galaxy counts playtime and syncs saves, so it starts the game when
        // it's there. Without it, the game's own program does.
        let launch = match galaxy {
            Some(galaxy) => Launch {
                target: galaxy.display().to_string(),
                args: Some(format!(
                    r#"/command=runGame /gameId={} /path="{}""#,
                    entry.id, entry.path
                )),
                working_dir: galaxy.parent().map(Path::to_path_buf),
            },
            None => Launch {
                target: entry.exe.clone(),
                args: Some(entry.launch_param.clone()).filter(|args| !args.trim().is_empty()),
                working_dir: Some(PathBuf::from(if entry.working_dir.is_empty() {
                    &entry.path
                } else {
                    &entry.working_dir
                })),
            },
        };
        games.push(FoundGame {
            source: Source::Gog,
            source_id: entry.id,
            title: entry.name.trim().to_owned(),
            install_dir: Some(folder),
            launch,
            last_played: None,
            playtime_minutes: None,
            size_bytes: None,
            cover: None,
            wide_art: None,
        });
    }
    // GOG games run without Galaxy, so there's no launcher to miss.
    Scan {
        outcome: Outcome::Found {
            games,
            launcher_missing: false,
        },
        problems,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures::{self, Temp};

    fn entries(temp: &Temp) -> Vec<Entry> {
        let root = temp.0.display().to_string().replace('\\', "\\\\");
        let text = crate::detect::read_text(&fixtures::dir("gog").join("registry.json"))
            .unwrap()
            .replace("%ROOT%", &root);
        for folder in ["Lighthouse Keeper", "Lighthouse Keeper DLC"] {
            std::fs::create_dir_all(temp.0.join(folder)).unwrap();
        }
        std::fs::write(temp.0.join("Lighthouse Keeper").join("keeper.exe"), b"").unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn finds_games_without_galaxy() {
        let temp = Temp::new("gog");
        let scan = scan(Some(entries(&temp)), None);
        let Outcome::Found { games, .. } = scan.outcome else {
            panic!("GOG should be found");
        };
        assert_eq!(games.len(), 1);
        let game = &games[0];
        assert_eq!(game.title, "Lighthouse Keeper");
        assert!(game.launch.target.ends_with("keeper.exe"));
        assert_eq!(game.launch.args.as_deref(), Some("-windowed"));
        assert!(scan.problems.join("\n").contains("Uninstalled Game"));
    }

    #[test]
    fn uses_galaxy_when_it_is_there() {
        let temp = Temp::new("gog-galaxy");
        let galaxy = PathBuf::from(r"C:\GOG Galaxy\GalaxyClient.exe");
        let scan = scan(Some(entries(&temp)), Some(&galaxy));
        let Outcome::Found { games, .. } = scan.outcome else {
            panic!("GOG should be found");
        };
        let launch = &games[0].launch;
        assert_eq!(launch.target, r"C:\GOG Galaxy\GalaxyClient.exe");
        assert!(
            launch
                .args
                .as_ref()
                .unwrap()
                .starts_with("/command=runGame /gameId=1207658930 /path=")
        );
    }

    #[test]
    fn no_registry_key_means_not_installed() {
        assert!(matches!(scan(None, None).outcome, Outcome::NotInstalled));
    }
}
