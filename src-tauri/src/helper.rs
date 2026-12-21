//! Starts the background helper.

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

/// The helper is installed next to the launcher. It watches this process and
/// exits by itself when the launcher does, even after a crash.
pub fn start() -> std::io::Result<()> {
    let program = std::env::current_exe()?.with_file_name("atelier-helper.exe");
    Command::new(program)
        .arg("--launcher")
        .arg(std::process::id().to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    Ok(())
}
