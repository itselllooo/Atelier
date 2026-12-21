//! How much memory Atelier uses, measured like Task Manager's Memory column.

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

use crate::processes::{Process, running};

/// Total for the launcher and every process it started: WebView2 runs as
/// several processes, and the helper is one more.
pub fn in_use() -> Option<u64> {
    let launcher = std::process::id();
    let total: u64 = family(launcher, &running())
        .into_iter()
        .filter_map(private_memory)
        .sum();
    (total > 0).then_some(total)
}

/// `root` and all its descendants.
fn family(root: u32, processes: &[Process]) -> Vec<u32> {
    let mut members = vec![root];
    let mut next = 0;
    while next < members.len() {
        let parent = members[next];
        next += 1;
        for process in processes {
            if process.parent == parent && !members.contains(&process.id) {
                members.push(process.id);
            }
        }
    }
    members
}

/// The private working set, which is what Task Manager shows. Windows reports
/// it since Windows 10 22H2; older versions fall back to private bytes, which
/// are somewhat higher.
fn private_memory(process_id: u32) -> Option<u64> {
    // SAFETY: each struct is zeroed and passed with its exact size, and the
    // process handle is checked, then closed once.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            return None;
        }
        let mut current: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
        let mut older: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        let bytes = if K32GetProcessMemoryInfo(
            process,
            (&raw mut current).cast(),
            size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
        ) != 0
        {
            Some(current.PrivateWorkingSetSize as u64)
        } else if K32GetProcessMemoryInfo(
            process,
            (&raw mut older).cast(),
            size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ) != 0
        {
            Some(older.PrivateUsage as u64)
        } else {
            None
        };
        CloseHandle(process);
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_children_and_grandchildren_only() {
        let process = |id, parent| Process { id, parent };
        let processes = [
            process(30, 20),
            process(20, 10),
            process(10, 1),
            process(21, 10),
            process(99, 1),
        ];
        let mut members = family(10, &processes);
        members.sort_unstable();
        assert_eq!(members, [10, 20, 21, 30]);
    }

    #[test]
    fn a_loop_of_reused_ids_still_ends() {
        let processes = [
            Process { id: 1, parent: 2 },
            Process { id: 2, parent: 1 },
            Process { id: 0, parent: 0 },
        ];
        assert_eq!(family(1, &processes), [1, 2]);
    }

    #[test]
    fn measures_this_process() {
        let bytes = in_use().unwrap();
        assert!(bytes > 100 * 1024, "{bytes} bytes is too little");
    }
}
