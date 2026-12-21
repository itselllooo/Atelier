//! Running programs on this PC.

use std::path::Path;

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

pub struct Process {
    pub id: u32,
    pub parent: u32,
    /// The program's file name, like `steam.exe`.
    pub name: String,
}

pub fn running() -> Vec<Process> {
    let mut processes = Vec::new();
    // SAFETY: the entry is zeroed and carries its size as the API requires, and
    // the snapshot handle is checked, then closed once.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return processes;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let end = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            processes.push(Process {
                id: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: String::from_utf16_lossy(&entry.szExeFile[..end]),
            });
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    processes
}

/// The full path of a process's program. Works without admin rights, also for
/// most programs that run as admin.
pub fn program_path(process_id: u32) -> Option<String> {
    // SAFETY: the handle is checked, used once, then closed; the buffer
    // length is passed in and updated by the call.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            return None;
        }
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut length,
        );
        CloseHandle(process);
        (ok != 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

/// Whether any program inside `folder` (or its subfolders) is running.
pub fn any_running_in(folder: &Path) -> bool {
    let folder = folder_prefix(folder);
    let own = std::process::id();
    running()
        .into_iter()
        .filter(|process| process.id != own && process.id != 0)
        .filter_map(|process| program_path(process.id))
        .any(|path| path.to_lowercase().starts_with(&folder))
}

/// Every running copy of one program.
pub fn copies_of(program: &Path) -> Vec<u32> {
    let Some(name) = program.file_name().map(|name| name.to_string_lossy()) else {
        return Vec::new();
    };
    running()
        .into_iter()
        .filter(|process| process.name.eq_ignore_ascii_case(&name))
        .filter(|process| {
            program_path(process.id).is_some_and(|path| {
                path.to_lowercase() == program.display().to_string().to_lowercase()
            })
        })
        .map(|process| process.id)
        .collect()
}

/// A folder as the start of every path inside it, in lowercase.
pub fn folder_prefix(folder: &Path) -> String {
    let mut prefix = folder
        .display()
        .to_string()
        .replace('/', "\\")
        .to_lowercase();
    if !prefix.ends_with('\\') {
        prefix.push('\\');
    }
    prefix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_this_test_program_by_its_folder() {
        let exe = std::env::current_exe().unwrap();
        // This process is skipped, so start another program from a known folder.
        let windows = std::env::var("SystemRoot").unwrap();
        let mut child =
            std::process::Command::new(Path::new(&windows).join("System32").join("cmd.exe"))
                .args(["/c", "ping -n 3 127.0.0.1 >nul"])
                .spawn()
                .unwrap();
        assert!(any_running_in(&Path::new(&windows).join("System32")));
        child.kill().ok();
        child.wait().ok();
        assert!(!any_running_in(
            &exe.parent().unwrap().join("Nothing runs here")
        ));
    }

    #[test]
    fn folder_prefixes_never_match_a_sibling() {
        assert_eq!(
            folder_prefix(Path::new(r"C:\Games\Hades")),
            r"c:\games\hades\"
        );
        assert!(
            !r"c:\games\hades ii\hades2.exe"
                .starts_with(&folder_prefix(Path::new(r"C:\Games\Hades")))
        );
    }
}
