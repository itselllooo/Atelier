//! Atelier's background helper. It has no window and no polling loop: it asks
//! Windows to wake it, so it uses no CPU while idle.
//!
//! It counts playtime, and keeps doing so after the launcher's window closes.
//! The performance overlay's measurements (Phase 7) go here too.
//!
//! `--stop` asks the copy that's running to save and exit, for the installer
//! and for builds: Windows doesn't let anyone replace a running program.

#![windows_subsystem = "windows"]

mod clock;
mod watch;
mod windows;

use std::process::ExitCode;
use std::time::Duration;

use atelier_core::instance::{Instance, LIBRARY_CHANGED, STOP_HELPER, Signal};

const NAME: &str = "Helper";

fn main() -> ExitCode {
    if std::env::args().any(|arg| arg == "--stop") {
        return stop();
    }
    // If one was just told to stop, it may still be on its way out.
    let Some(_instance) = Instance::acquire(NAME, Duration::from_secs(3)) else {
        return ExitCode::SUCCESS;
    };
    let (Some(stop), Some(changed)) =
        (Signal::listen(STOP_HELPER), Signal::listen(LIBRARY_CHANGED))
    else {
        return ExitCode::FAILURE;
    };
    watch::run(&stop, &changed);
    ExitCode::SUCCESS
}

fn stop() -> ExitCode {
    if !Signal::send(STOP_HELPER) {
        return ExitCode::SUCCESS;
    }
    match Instance::acquire(NAME, Duration::from_secs(5)) {
        Some(_) => {
            // It's done, but Windows needs a moment to let go of its file.
            std::thread::sleep(Duration::from_millis(300));
            ExitCode::SUCCESS
        }
        None => ExitCode::FAILURE,
    }
}
