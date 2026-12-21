//! Makes sure only one copy of each program runs.

use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

/// Held for as long as this copy of the program runs. Windows releases it by
/// itself if the program crashes.
pub struct Instance(HANDLE);

impl Instance {
    /// Returns `None` if another copy is still running after `patience`.
    pub fn acquire(program: &str, patience: Duration) -> Option<Self> {
        let suffix = if cfg!(debug_assertions) { ".Dev" } else { "" };
        let name = wide(&format!("Local\\Atelier.{program}{suffix}"));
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

        drop(first);
        let accepted =
            std::thread::spawn(move || Instance::acquire(&name, Duration::ZERO).is_some());
        assert!(accepted.join().unwrap());
    }
}
