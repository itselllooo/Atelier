//! Starting a store's game without its store, to save the memory its launcher
//! uses. Atelier only does this when the game allows it: it never removes or
//! tricks copy protection, sign-in or anti-cheat.

use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::library::fold_title;

/// Why a game has to start through its store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NeedsStore {
    /// Steam's copy protection is built into the program.
    Protection,
    /// The anti-cheat expects the store to start the game.
    AntiCheat,
    /// Atelier can't tell which program is the game.
    NoProgram,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Direct {
    pub program: Option<PathBuf>,
    pub needs_store: Option<NeedsStore>,
    /// The game talks to Steam, so it may open Steam by itself.
    pub may_open_store: bool,
}

/// Deep enough for `Game\Binaries\Win64\Game.exe`.
const DEPTH: usize = 5;
/// Large games have hundreds of thousands of files; stop somewhere.
const MAX_FILES: usize = 40_000;

/// Programs that come with games but aren't the game.
const TOOLS: &[&str] = &[
    "unins",
    "setup",
    "install",
    "redist",
    "crash",
    "report",
    "prereq",
    "dxwebsetup",
    "helper",
    "updater",
    "cefprocess",
    "subprocess",
    "dotnet",
    "7z",
    "touchup",
    "cleanup",
    "benchmark",
    "editor",
    "server",
];

struct Program {
    path: PathBuf,
    depth: usize,
    size: u64,
}

#[derive(Default)]
struct Findings {
    programs: Vec<Program>,
    anti_cheat: bool,
    steam_library: bool,
}

pub fn check(folder: &Path, title: &str) -> Direct {
    let findings = look_through(folder);

    let title = letters(title);
    let folder_name = folder
        .file_name()
        .map(|name| letters(&name.to_string_lossy()))
        .unwrap_or_default();
    // A program named like the game wins, then the one nearest the top, then
    // the largest.
    let program = findings
        .programs
        .into_iter()
        .max_by_key(|program| {
            let name = program
                .path
                .file_stem()
                .map(|name| letters(&name.to_string_lossy()))
                .unwrap_or_default();
            let named_like_it = name.len() >= 3
                && [&title, &folder_name].iter().any(|wanted| {
                    !wanted.is_empty()
                        && (wanted.contains(name.as_str()) || name.contains(wanted.as_str()))
                });
            (
                named_like_it,
                std::cmp::Reverse(program.depth),
                program.size,
            )
        })
        .map(|program| program.path);

    let needs_store = if findings.anti_cheat {
        Some(NeedsStore::AntiCheat)
    } else {
        match &program {
            None => Some(NeedsStore::NoProgram),
            Some(program) if has_steam_protection(program) => Some(NeedsStore::Protection),
            Some(_) => None,
        }
    };
    Direct {
        program,
        needs_store,
        may_open_store: findings.steam_library,
    }
}

/// Level by level, so the programs near the top are found first.
fn look_through(folder: &Path) -> Findings {
    let mut findings = Findings::default();
    let mut folders = VecDeque::from([(folder.to_path_buf(), 0)]);
    let mut seen = 0;
    while let Some((folder, depth)) = folders.pop_front() {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MAX_FILES {
                return findings;
            }
            look_at(&entry, depth, &mut findings, &mut folders);
        }
    }
    findings
}

fn look_at(
    entry: &std::fs::DirEntry,
    depth: usize,
    findings: &mut Findings,
    folders: &mut VecDeque<(PathBuf, usize)>,
) {
    let name = entry.file_name().to_string_lossy().to_lowercase();
    let Ok(kind) = entry.file_type() else {
        return;
    };
    if ["easyanticheat", "battleye"]
        .iter()
        .any(|anti_cheat| name.starts_with(anti_cheat))
        || name == "start_protected_game.exe"
    {
        findings.anti_cheat = true;
    }
    if kind.is_dir() {
        if depth < DEPTH && !name.starts_with('_') && !name.starts_with('.') {
            folders.push_back((entry.path(), depth + 1));
        }
    } else if name.starts_with("steam_api") && name.ends_with(".dll") {
        findings.steam_library = true;
    } else if let Some(stem) = name.strip_suffix(".exe")
        && !TOOLS.iter().any(|tool| stem.contains(tool))
    {
        findings.programs.push(Program {
            path: entry.path(),
            depth,
            size: entry.metadata().map_or(0, |meta| meta.len()),
        });
    }
}

/// Letters only, so "obs64" matches "OBS Studio".
fn letters(name: &str) -> String {
    fold_title(name)
        .chars()
        .filter(|c| c.is_alphabetic())
        .collect()
}

/// Steam's protection adds a section named `.bind` to the program.
fn has_steam_protection(program: &Path) -> bool {
    let mut start = Vec::new();
    std::fs::File::open(program)
        .and_then(|file| file.take(4096).read_to_end(&mut start))
        .is_ok_and(|_| start.windows(5).any(|part| part == b".bind"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::fixtures::Temp;

    fn write(folder: &Path, file: &str, contents: &[u8]) {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    fn name(direct: &Direct) -> String {
        let program = direct.program.as_ref().unwrap();
        program.file_name().unwrap().to_string_lossy().into_owned()
    }

    #[test]
    fn picks_the_program_named_like_the_game() {
        let temp = Temp::new("direct-obs");
        write(&temp.0, r"bin\64bit\obs64.exe", b"MZ");
        write(&temp.0, r"bin\64bit\obs-ffmpeg-mux.exe", &[b'M'; 900]);
        write(&temp.0, r"unins000.exe", &[b'M'; 5000]);
        let direct = check(&temp.0, "OBS Studio");
        assert_eq!(name(&direct), "obs64.exe");
        assert_eq!(direct.needs_store, None);
        assert!(!direct.may_open_store);
    }

    #[test]
    fn falls_back_to_the_program_nearest_the_top() {
        let temp = Temp::new("direct-top");
        write(&temp.0, "Start.exe", b"MZ");
        write(&temp.0, r"Engine\Binaries\Big.exe", &[b'M'; 9000]);
        write(&temp.0, "UnityCrashHandler64.exe", &[b'M'; 9000]);
        write(&temp.0, "steam_api64.dll", b"");
        let direct = check(&temp.0, "Paper Lanterns");
        assert_eq!(name(&direct), "Start.exe");
        assert!(direct.may_open_store);
    }

    #[test]
    fn protected_games_keep_their_store() {
        let temp = Temp::new("direct-bind");
        let mut program = vec![0u8; 600];
        program.extend_from_slice(b".bind\0\0\0");
        write(&temp.0, "paperlanterns.exe", &program);
        let direct = check(&temp.0, "Paper Lanterns");
        assert_eq!(direct.needs_store, Some(NeedsStore::Protection));

        let temp = Temp::new("direct-anticheat");
        write(&temp.0, "Game.exe", b"MZ");
        write(&temp.0, r"EasyAntiCheat\Settings.json", b"{}");
        assert_eq!(
            check(&temp.0, "Game").needs_store,
            Some(NeedsStore::AntiCheat)
        );

        let temp = Temp::new("direct-empty");
        assert_eq!(
            check(&temp.0, "Game").needs_store,
            Some(NeedsStore::NoProgram)
        );
    }
}
