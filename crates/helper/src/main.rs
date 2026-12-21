//! Atelier's background helper. It has no window and no polling loop: it asks
//! Windows to wake it, so it uses no CPU while idle.
//!
//! For now it only follows the launcher and exits with it. Playtime tracking
//! (Phase 4) and the performance overlay's measurements (Phase 7) go here.

#![windows_subsystem = "windows"]

use std::process::ExitCode;
use std::time::Duration;

use atelier_core::instance::Instance;
use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};

fn main() -> ExitCode {
    let Some(launcher) = launcher_id(std::env::args().skip(1)) else {
        return ExitCode::FAILURE;
    };
    // If the launcher was closed and reopened quickly, the previous helper may
    // still be on its way out: give it a moment.
    let Some(_instance) = Instance::acquire("Helper", Duration::from_secs(3)) else {
        return ExitCode::SUCCESS;
    };
    if wait_for_exit(launcher) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Reads `--launcher <process id>`.
fn launcher_id(mut args: impl Iterator<Item = String>) -> Option<u32> {
    args.find(|arg| arg == "--launcher")?;
    args.next()?.parse().ok()
}

/// Sleeps until the process ends. Returns false if waiting isn't possible.
fn wait_for_exit(process_id: u32) -> bool {
    // SAFETY: plain Windows calls. The handle is checked, then closed once.
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, process_id);
        if process.is_null() {
            // It's already gone.
            return true;
        }
        let result = WaitForSingleObject(process, INFINITE);
        CloseHandle(process);
        result == WAIT_OBJECT_0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<u32> {
        launcher_id(args.iter().map(ToString::to_string))
    }

    #[test]
    fn reads_the_launcher_id() {
        assert_eq!(parse(&["--launcher", "1234"]), Some(1234));
    }

    #[test]
    fn refuses_to_run_without_a_launcher() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&["--launcher"]), None);
        assert_eq!(parse(&["--launcher", "steam"]), None);
    }

    #[test]
    fn returns_when_the_process_ends() {
        let mut child = std::process::Command::new("cmd")
            .args(["/c", "exit"])
            .spawn()
            .unwrap();
        assert!(wait_for_exit(child.id()));
        child.wait().unwrap();
    }
}
