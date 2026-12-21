//! Makes sure only one copy of each program runs, and lets the launcher and
//! the helper wake each other.

use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, OpenMutexW, ReleaseMutex,
    SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForSingleObject,
};

use crate::detect::registry::{self, Root};
use crate::library::text_key;
use crate::paths;

/// The launcher changed the library or the settings.
pub const LIBRARY_CHANGED: &str = "Helper.Changed";
/// The helper should save and exit: an installer needs its file.
pub const STOP_HELPER: &str = "Helper.Stop";
/// The helper noticed a game starting or ending.
pub const PLAYED: &str = "Played";

/// Development copies and tests with their own data get names of their own, so
/// they never mix with the installed Atelier.
fn object_name(name: &str) -> Vec<u16> {
    wide(&format!("Local\\{}", own_name(name)))
}

fn own_name(name: &str) -> String {
    let mut full = format!("Atelier.{name}");
    if paths::is_development() {
        full.push_str(".Dev");
    }
    if let Some(dir) = paths::test_dir() {
        full.push('.');
        full.push_str(&text_key(&dir.display().to_string().to_lowercase()));
    }
    full
}

/// Held for as long as this copy of the program runs. Windows releases it by
/// itself if the program crashes.
pub struct Instance(HANDLE);

impl Instance {
    /// Returns `None` if another copy is still running after `patience`.
    pub fn acquire(program: &str, patience: Duration) -> Option<Self> {
        let name = object_name(program);
        // SAFETY: `name` is a null-terminated UTF-16 string that outlives the call.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return None;
        }
        let patience = u32::try_from(patience.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: `handle` is a valid mutex handle.
        match unsafe { WaitForSingleObject(handle, patience) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Some(Self(handle)),
            _ => {
                // SAFETY: `handle` is valid and not used again.
                unsafe { CloseHandle(handle) };
                None
            }
        }
    }

    /// Whether a copy of `program` is running now.
    pub fn is_running(program: &str) -> bool {
        let name = object_name(program);
        // SAFETY: the name outlives the call, and the handle is checked, then
        // closed once.
        unsafe {
            let handle = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
            if handle.is_null() {
                return false;
            }
            CloseHandle(handle);
        }
        true
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: this value owns the handle, and the raw pointer inside keeps
        // it on the thread that acquired the mutex.
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

/// Something one program waits for and the other sends. Waiting uses no CPU.
pub struct Signal(HANDLE);

impl Signal {
    /// Starts listening. Signals sent before this are lost.
    pub fn listen(name: &str) -> Option<Self> {
        let name = object_name(name);
        // SAFETY: the name is null-terminated and outlives the call.
        let handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        (!handle.is_null()).then_some(Self(handle))
    }

    /// Sleeps until the signal comes. False if waiting isn't possible.
    pub fn wait(&self) -> bool {
        // SAFETY: this value owns a valid event handle.
        unsafe { WaitForSingleObject(self.0, INFINITE) == WAIT_OBJECT_0 }
    }

    /// For waiting for several things at once.
    pub fn handle(&self) -> HANDLE {
        self.0
    }

    /// False if nobody is listening.
    pub fn send(name: &str) -> bool {
        let name = object_name(name);
        // SAFETY: the name outlives the call, and the handle is checked, then
        // closed once.
        unsafe {
            let handle = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
            if handle.is_null() {
                return false;
            }
            let sent = SetEvent(handle) != 0;
            CloseHandle(handle);
            sent
        }
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        // SAFETY: this value owns the handle.
        unsafe { CloseHandle(self.0) };
    }
}

/// True the first time it's asked about `name` since the user signed in to
/// Windows, by any copy of the program.
pub fn first_this_session(name: &str) -> bool {
    registry::create_until_sign_out(Root::CurrentUser, &format!(r"Software\{}", own_name(name)))
}

/// Text as a null-terminated UTF-16 string, for Windows calls.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_copy_is_refused_until_the_first_ends() {
        let name = format!("Test{}", std::process::id());
        let first = Instance::acquire(&name, Duration::ZERO);
        assert!(first.is_some());

        // A mutex can be taken twice by the same thread, so ask from another.
        let other = name.clone();
        let refused = std::thread::spawn(move || {
            Instance::acquire(&other, Duration::from_millis(20)).is_none()
        });
        assert!(refused.join().unwrap());
        assert!(Instance::is_running(&name));

        drop(first);
        assert!(!Instance::is_running(&name));
        let accepted =
            std::thread::spawn(move || Instance::acquire(&name, Duration::ZERO).is_some());
        assert!(accepted.join().unwrap());
    }

    #[test]
    fn only_the_first_time_is_the_first() {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyW};
        let name = format!("TestFirst{}", std::process::id());
        let key = wide(&format!(r"Software\{}", own_name(&name)));
        // SAFETY: the key's name is null-terminated and outlives the call.
        let forget = || unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, key.as_ptr()) };
        assert!(first_this_session(&name));
        assert!(!first_this_session(&name));
        forget();
        assert!(first_this_session(&name), "as after signing in again");
        forget();
    }

    #[test]
    fn signals_reach_whoever_listens() {
        let name = format!("TestSignal{}", std::process::id());
        assert!(!Signal::send(&name), "nobody listens yet");
        let signal = Signal::listen(&name).unwrap();
        assert!(Signal::send(&name));
        assert!(signal.wait());
        drop(signal);
        assert!(!Signal::send(&name));
    }
}
