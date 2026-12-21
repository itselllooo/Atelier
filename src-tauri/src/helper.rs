//! Starts and stops the background helper, and listens to it.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use atelier_core::instance::{Instance, LIBRARY_CHANGED, PLAYED, STOP_HELPER, Signal};
use atelier_core::{log, paths};
use tauri::{AppHandle, Emitter};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

/// The name it runs under (see crates/helper/src/main.rs).
pub const NAME: &str = "Helper";

/// The helper is installed next to the launcher.
pub fn program() -> std::io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("atelier-helper.exe"))
}

/// Starts it, unless it's already there. It keeps counting after the window
/// closes, until the user signs out of Windows. The launcher works without its
/// helper, so a failure is only noted.
pub fn start() {
    if Instance::is_running(NAME) {
        Signal::send(LIBRARY_CHANGED);
        return;
    }
    let started = program().and_then(|program| {
        let mut command = Command::new(&program);
        if let Some(folder) = program.parent() {
            // Otherwise it would hold on to whatever folder Atelier was
            // started from.
            command.current_dir(folder);
        }
        if paths::is_development() {
            command.env(paths::DEVELOPMENT, "1");
        }
        command.creation_flags(CREATE_NO_WINDOW).spawn()
    });
    if let Err(error) = started {
        log::write(&format!("The background helper didn't start: {error}"));
    }
}

/// Starts it and waits until it's there, for the switch in Settings.
pub fn turn_on() {
    start();
    wait_until(true);
}

/// Asks it to save and exit, and waits until it has.
pub fn turn_off() {
    Signal::send(STOP_HELPER);
    wait_until(false);
}

fn wait_until(running: bool) {
    for _ in 0..40 {
        if Instance::is_running(NAME) == running {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Refreshes the interface when a game starts or ends while the window is
/// open. The thread sleeps until the helper says so.
pub fn follow(app: &AppHandle) {
    let app = app.clone();
    let listening = std::thread::Builder::new()
        .name("played".into())
        .spawn(move || {
            let Some(played) = Signal::listen(PLAYED) else {
                return;
            };
            while played.wait() {
                let _ = app.emit("library-changed", ());
            }
        });
    if let Err(error) = listening {
        log::write(&format!("The window can't follow the helper: {error}"));
    }
}
