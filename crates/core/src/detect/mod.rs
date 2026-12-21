//! Finding installed games. Each store has its own module. They all handle a
//! missing store, moved folders, broken files and non-English paths: a problem
//! with one game is noted and that game is skipped, never the whole scan.

pub mod direct;
pub mod epic;
pub mod gog;
pub mod registry;
pub mod steam;
pub mod vdf;

use std::path::{Path, PathBuf};

use crate::source::Source;

/// An installed game, as a store describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundGame {
    pub source: Source,
    /// The store's own id for the game.
    pub source_id: String,
    pub title: String,
    pub install_dir: Option<PathBuf>,
    pub launch: Launch,
    /// Unix seconds, when the store knows.
    pub last_played: Option<i64>,
    pub playtime_minutes: Option<u32>,
    pub size_bytes: Option<u64>,
    /// Earned and total, when the store keeps count on this PC.
    pub achievements: Option<(u32, u32)>,
    pub art: Art,
}

/// Artwork files the store already keeps on this PC.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Art {
    pub cover: Option<PathBuf>,
    pub wide: Option<PathBuf>,
    pub hero: Option<PathBuf>,
    pub logo: Option<PathBuf>,
}

/// How to start a game: an address like `steam://rungameid/620`, or a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub target: String,
    pub args: Option<String>,
    pub working_dir: Option<PathBuf>,
}

impl Launch {
    pub fn address(address: String) -> Self {
        Self {
            target: address,
            args: None,
            working_dir: None,
        }
    }
}

/// True for addresses like `steam://…`, false for programs on disk.
pub fn is_address(target: &str) -> bool {
    target.split_once("://").is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
    })
}

#[derive(Debug)]
pub enum Outcome {
    /// The store isn't on this PC.
    NotInstalled,
    Found {
        games: Vec<FoundGame>,
        /// The games are still listed, but the program that starts them is
        /// gone.
        launcher_missing: bool,
    },
}

#[derive(Debug)]
pub struct Scan {
    pub outcome: Outcome,
    /// What was skipped and why, for the log.
    pub problems: Vec<String>,
}

impl Scan {
    fn not_installed() -> Self {
        Self {
            outcome: Outcome::NotInstalled,
            problems: Vec::new(),
        }
    }
}

/// Looks through one store on this PC. `steam_folder` overrides where Steam is,
/// for people who moved it.
pub fn scan(source: Source, steam_folder: Option<&Path>) -> Scan {
    match source {
        Source::Steam => match steam_folder.map(Path::to_path_buf).or_else(steam::find) {
            Some(root) => steam::scan(&root),
            None => Scan::not_installed(),
        },
        Source::Epic => epic::scan(&epic::Places::on_this_pc()),
        Source::Gog => gog::scan(gog::read_registry()),
        Source::Xbox | Source::Custom => Scan::not_installed(),
    }
}

/// Reads a text file. Bad characters are replaced rather than failing.
pub(crate) fn read_text(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes)
        .trim_start_matches('\u{feff}')
        .to_owned())
}

#[cfg(test)]
pub(crate) mod fixtures {
    use std::path::{Path, PathBuf};

    pub fn dir(store: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(store)
    }

    /// An empty folder with a non-English name, removed after the test.
    pub struct Temp(pub PathBuf);

    impl Temp {
        pub fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "atelier-{name}-{}-Données ゲーム",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_address;

    #[test]
    fn tells_addresses_from_programs() {
        assert!(is_address("steam://rungameid/620"));
        assert!(is_address(
            "com.epicgames.launcher://apps/a%3Ab%3Ac?action=launch"
        ));
        assert!(!is_address(r"C:\Games\Tidewater\tidewater.exe"));
        assert!(!is_address(r"\\server\share\game.exe"));
    }
}
