//! Starting a game, then closing the window to free its memory once the game
//! is running.
//!
//! Stores start games their own way (Steam may update first), so Atelier
//! watches the game's folder: when a program from it runs, the game has
//! started. That check runs once a second for at most two minutes, only while
//! the user is waiting.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use atelier_core::detect::{direct, is_address};
use atelier_core::instance::{LIBRARY_CHANGED, Signal};
use atelier_core::library::GameLaunch;
use atelier_core::processes;
use atelier_core::source::Source;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use windows::Win32::Foundation::{
    ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, ERROR_NO_ASSOCIATION, ERROR_PATH_NOT_FOUND,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use crate::commands::{CLOSE_ON_PLAY, Database};
use crate::files;
use crate::scan::{Scanner, State as ScanState};

const WAIT: Duration = Duration::from_secs(120);
const CHECK_EVERY: Duration = Duration::from_secs(1);

/// The game being waited for, and a way to stop waiting.
#[derive(Default)]
pub struct Launches(Mutex<Option<Arc<AtomicBool>>>);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Status {
    Started,
    NotStarted,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LaunchEvent {
    id: i64,
    status: Status,
}

#[tauri::command(async)]
pub fn play(
    id: i64,
    app: AppHandle,
    database: State<'_, Database>,
    scanner: State<'_, Scanner>,
    launches: State<'_, Launches>,
) -> Result<(), String> {
    let game = database
        .with(|store| store.launch_info(id))?
        .ok_or("This game isn’t installed anymore. Press Refresh to update the library.")?;
    let game = match without_store(&game) {
        Some(direct) => direct,
        None => match store_problem(game.source, scanner.state_of(game.source)) {
            Some(problem) => return Err(problem),
            None => game,
        },
    };
    open(&game)?;
    let _ = database.with(|store| store.mark_played(id, crate::now()));
    let _ = app.emit("library-changed", ());
    // Two games can share a program, like an emulator's: the helper takes the
    // one played last.
    Signal::send(LIBRARY_CHANGED);

    let stop = Arc::new(AtomicBool::new(false));
    if let Some(previous) = launches
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(stop.clone())
    {
        previous.store(true, Ordering::Relaxed);
    }
    let folder = game
        .install_dir
        .as_deref()
        .map(PathBuf::from)
        .or_else(|| files::program_folder(&game.target));
    std::thread::spawn(move || watch(&app, id, folder.as_deref(), &stop));
    Ok(())
}

/// The game's own program instead of its store's address, if the user chose
/// that and the game still allows it. An update can change that.
fn without_store(game: &GameLaunch) -> Option<GameLaunch> {
    if !game.direct_start || !is_address(&game.target) {
        return None;
    }
    let found = direct::check(Path::new(game.install_dir.as_deref()?), &game.title);
    let program = found.program.filter(|_| found.needs_store.is_none())?;
    Some(GameLaunch {
        working_dir: program.parent().map(|dir| dir.display().to_string()),
        target: program.display().to_string(),
        args: None,
        ..game.clone()
    })
}

/// Stops waiting for the game to start. The window stays open.
#[tauri::command]
pub fn stop_waiting(launches: State<'_, Launches>) {
    if let Some(stop) = launches
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    {
        stop.store(true, Ordering::Relaxed);
    }
}

fn store_problem(source: Source, state: Option<ScanState>) -> Option<String> {
    let missing = match state {
        Some(ScanState::LauncherMissing) => true,
        Some(ScanState::NotInstalled) => source != Source::Gog && source != Source::Custom,
        _ => false,
    };
    missing.then(|| {
        let store = match source {
            Source::Epic => "the Epic Games Launcher",
            other => other.name(),
        };
        format!("This game can’t start until {store} is back on this PC.")
    })
}

/// Waits until a program from `folder` runs. `None` if told to stop first.
fn wait_for_start(
    folder: &Path,
    wait: Duration,
    every: Duration,
    stop: &AtomicBool,
) -> Option<bool> {
    let mut waited = Duration::ZERO;
    loop {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        if processes::any_running_in(folder) {
            return Some(true);
        }
        if waited >= wait {
            return Some(false);
        }
        std::thread::sleep(every);
        waited += every;
    }
}

fn watch(app: &AppHandle, id: i64, folder: Option<&Path>, stop: &AtomicBool) {
    let started = match folder {
        Some(folder) => wait_for_start(folder, WAIT, CHECK_EVERY, stop),
        // An address with no known folder: Windows accepted it, which is
        // all Atelier can know.
        None => {
            std::thread::sleep(Duration::from_secs(3));
            (!stop.load(Ordering::Relaxed)).then_some(true)
        }
    };
    let Some(started) = started else {
        return;
    };
    if stop.load(Ordering::Relaxed) {
        return;
    }
    let status = if started {
        Status::Started
    } else {
        Status::NotStarted
    };
    let _ = app.emit("launch-status", LaunchEvent { id, status });
    if !started {
        return;
    }
    let close = app
        .state::<Database>()
        .with(|store| store.flag(CLOSE_ON_PLAY, true))
        .unwrap_or(true);
    if close {
        // Frees the window's memory: nothing of it stays behind.
        app.exit(0);
    } else if let Some(window) = app.get_webview_window("main") {
        let _ = window.minimize();
    }
}

/// Asks Windows to open the game, the same way a double-click would. Windows
/// shows its own prompt if the game needs admin rights.
fn open(game: &GameLaunch) -> Result<(), String> {
    let target = game.target.clone();
    let args = game.args.clone();
    let folder = game.working_dir.clone();
    let title = game.title.clone();
    if !is_address(&target) && !Path::new(&target).is_file() {
        return Err(format!(
            "{title}’s program wasn’t found. It may have been moved or deleted."
        ));
    }
    std::thread::spawn(move || {
        // SAFETY: COM is initialized and released on this thread, and every
        // string outlives the call that uses it.
        unsafe {
            let initialized =
                CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
            let file = HSTRING::from(target.as_str());
            let parameters = args.as_deref().map(HSTRING::from);
            let directory = folder.as_deref().map(HSTRING::from);
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                lpVerb: w!("open"),
                lpFile: PCWSTR(file.as_ptr()),
                lpParameters: parameters
                    .as_ref()
                    .map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
                lpDirectory: directory
                    .as_ref()
                    .map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            let result = ShellExecuteExW(&mut info);
            if initialized {
                CoUninitialize();
            }
            result.map_err(|error| {
                let code = error.code();
                if code == ERROR_CANCELLED.to_hresult() {
                    format!(
                        "{title} didn’t start: Windows asked for permission and it wasn’t given."
                    )
                } else if code == ERROR_FILE_NOT_FOUND.to_hresult()
                    || code == ERROR_PATH_NOT_FOUND.to_hresult()
                {
                    format!("{title}’s program wasn’t found. It may have been moved or deleted.")
                } else if code == ERROR_NO_ASSOCIATION.to_hresult() {
                    format!("Windows doesn’t know how to start {title}. Is its store installed?")
                } else {
                    format!("{title} didn’t start: {}", error.message())
                }
            })
        }
    })
    .join()
    .unwrap_or_else(|_| Err("The game couldn’t be started.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_millis(50);

    #[test]
    fn notices_a_game_that_starts() {
        let windows = std::env::var("SystemRoot").unwrap();
        let folder = Path::new(&windows).join("System32");
        let mut child = std::process::Command::new(folder.join("cmd.exe"))
            .args(["/c", "ping -n 3 127.0.0.1 >nul"])
            .spawn()
            .unwrap();
        let started = wait_for_start(&folder, SHORT * 4, SHORT, &AtomicBool::new(false));
        child.kill().ok();
        child.wait().ok();
        assert_eq!(started, Some(true));
    }

    #[test]
    fn gives_up_when_nothing_starts() {
        let folder = std::env::temp_dir().join("atelier-nothing-runs-here");
        let started = wait_for_start(&folder, SHORT * 3, SHORT, &AtomicBool::new(false));
        assert_eq!(started, Some(false));
    }

    #[test]
    fn stops_waiting_when_asked() {
        let folder = std::env::temp_dir().join("atelier-nothing-runs-here");
        let started = wait_for_start(
            &folder,
            Duration::from_secs(60),
            SHORT,
            &AtomicBool::new(true),
        );
        assert_eq!(started, None);
    }

    #[test]
    fn starts_the_program_only_when_asked_and_allowed() {
        let folder = std::env::temp_dir().join(format!("atelier-direct-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("lanterns.exe"), b"MZ").unwrap();
        let mut game = GameLaunch {
            id: 1,
            source: Source::Steam,
            title: "Lanterns".into(),
            target: "steam://rungameid/1".into(),
            args: None,
            working_dir: None,
            install_dir: Some(folder.display().to_string()),
            direct_start: false,
        };
        assert_eq!(without_store(&game), None);
        game.direct_start = true;
        let direct = without_store(&game).unwrap();
        assert!(direct.target.ends_with("lanterns.exe"));
        assert_eq!(direct.working_dir, game.install_dir);

        // An update brings anti-cheat: back to the store.
        std::fs::create_dir_all(folder.join("EasyAntiCheat")).unwrap();
        assert_eq!(without_store(&game), None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_missing_store_blocks_its_games_only() {
        assert!(store_problem(Source::Steam, Some(ScanState::NotInstalled)).is_some());
        assert!(
            store_problem(Source::Epic, Some(ScanState::LauncherMissing))
                .unwrap()
                .contains("Epic Games Launcher")
        );
        assert!(store_problem(Source::Gog, Some(ScanState::NotInstalled)).is_none());
        assert!(store_problem(Source::Steam, Some(ScanState::Found)).is_none());
        assert!(
            store_problem(Source::Steam, None).is_none(),
            "unknown until a scan says so"
        );
    }
}
