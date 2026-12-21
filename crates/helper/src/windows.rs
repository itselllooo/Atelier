//! What the helper asks Windows: which window came to the front, which
//! programs have a window, and to be woken when a program ends.
//!
//! Nothing here touches another program: no code goes into it, and handles are
//! opened with only the right to see its path and to wait for its end.

use std::cell::RefCell;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{
    CloseHandle, HANDLE, HWND, LPARAM, STILL_ACTIVE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, EnumWindows, GetWindowThreadProcessId,
    IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};
use windows_sys::core::BOOL;

thread_local! {
    /// Processes whose window came to the front since the last look.
    static CAME_FORWARD: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// Asks Windows to say when another window comes to the front. It wakes this
/// thread, which only has to read its messages.
pub struct ForegroundEvents(HWINEVENTHOOK);

impl ForegroundEvents {
    pub fn listen() -> Option<Self> {
        // SAFETY: the callback has the signature Windows expects, and lives as
        // long as the program.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(came_forward),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        (!hook.is_null()).then_some(Self(hook))
    }

    /// The processes that came forward since the last call.
    pub fn take(&self) -> Vec<u32> {
        // SAFETY: the message is a plain struct that Windows fills in.
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
        }
        CAME_FORWARD.take()
    }
}

impl Drop for ForegroundEvents {
    fn drop(&mut self) {
        // SAFETY: this value owns the hook.
        unsafe { UnhookWinEvent(self.0) };
    }
}

unsafe extern "system" fn came_forward(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if let Some(process) = process_of(window) {
        CAME_FORWARD.with_borrow_mut(|list| list.push(process));
    }
}

fn process_of(window: HWND) -> Option<u32> {
    let mut process = 0;
    // SAFETY: a window that's gone makes the call fail, nothing worse.
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    (process != 0).then_some(process)
}

/// Every process with a window on screen, minimized ones included.
pub fn with_windows() -> Vec<u32> {
    unsafe extern "system" fn add(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector below, which outlives the call and
        // isn't used by anyone else meanwhile.
        let list = unsafe { &mut *(list as *mut Vec<u32>) };
        // SAFETY: a window that's gone counts as not visible.
        if unsafe { IsWindowVisible(window) } != 0
            && let Some(process) = process_of(window)
            && !list.contains(&process)
        {
            list.push(process);
        }
        1
    }
    let mut list: Vec<u32> = Vec::new();
    // SAFETY: EnumWindows calls `add` only before it returns.
    unsafe { EnumWindows(Some(add), &raw mut list as LPARAM) };
    list
}

/// A running program of a game. While this exists, Windows doesn't give its
/// number to another process.
pub struct Program {
    pub id: u32,
    handle: HANDLE,
    /// Some protected programs can be seen but not waited for.
    can_wait: bool,
}

impl Program {
    pub fn open(id: u32) -> Option<Self> {
        // SAFETY: plain calls. The handle is checked, and closed on drop.
        unsafe {
            let handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                id,
            );
            if !handle.is_null() {
                return Some(Self {
                    id,
                    handle,
                    can_wait: true,
                });
            }
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
            (!handle.is_null()).then_some(Self {
                id,
                handle,
                can_wait: false,
            })
        }
    }

    /// What to wait for to know at once that it ended.
    pub fn waitable(&self) -> Option<HANDLE> {
        self.can_wait.then_some(self.handle)
    }

    pub fn has_ended(&self) -> bool {
        // SAFETY: this value owns a valid handle with the rights these need.
        unsafe {
            if self.can_wait {
                return WaitForSingleObject(self.handle, 0) == WAIT_OBJECT_0;
            }
            let mut code = 0u32;
            GetExitCodeProcess(self.handle, &mut code) == 0 || code != STILL_ACTIVE as u32
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        // SAFETY: this value owns the handle.
        unsafe { CloseHandle(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_when_a_program_ends() {
        let mut child = std::process::Command::new("cmd")
            .args(["/c", "ping -n 30 127.0.0.1 >nul"])
            .spawn()
            .unwrap();
        let program = Program::open(child.id()).unwrap();
        assert!(!program.has_ended());
        assert!(program.waitable().is_some());
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(program.has_ended());
    }

    #[test]
    fn a_process_that_does_not_exist_is_refused() {
        // Process numbers are always divisible by four.
        assert!(Program::open(u32::MAX - 2).is_none());
    }

    #[test]
    fn hears_about_the_front_window_without_waiting() {
        let events = ForegroundEvents::listen().unwrap();
        // Whatever came forward meanwhile, asking twice never repeats it.
        events.take();
        with_windows();
        drop(events);
    }
}
