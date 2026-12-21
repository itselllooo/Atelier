//! Reading the Windows registry.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ,
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};

use crate::instance::wide;

#[derive(Clone, Copy)]
pub enum Root {
    CurrentUser,
    LocalMachine,
    ClassesRoot,
}

impl Root {
    fn handle(self) -> HKEY {
        match self {
            Root::CurrentUser => HKEY_CURRENT_USER,
            Root::LocalMachine => HKEY_LOCAL_MACHINE,
            Root::ClassesRoot => HKEY_CLASSES_ROOT,
        }
    }
}

/// A text value, with %VARIABLES% expanded. `None` for the key's default value.
pub fn text(root: Root, key: &str, name: Option<&str>) -> Option<String> {
    let key = wide(key);
    let name = name.map(wide);
    let name_ptr = name.as_ref().map_or(std::ptr::null(), |name| name.as_ptr());
    let mut bytes = 0u32;
    // SAFETY: both calls get valid null-terminated strings, and the second
    // gets a buffer of the size the first one asked for.
    unsafe {
        let status = RegGetValueW(
            root.handle(),
            key.as_ptr(),
            name_ptr,
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut bytes,
        );
        if status != ERROR_SUCCESS || bytes == 0 {
            return None;
        }
        let mut buffer = vec![0u16; (bytes as usize).div_ceil(2)];
        let status = RegGetValueW(
            root.handle(),
            key.as_ptr(),
            name_ptr,
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        );
        if status != ERROR_SUCCESS {
            return None;
        }
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }
}

/// The names of the keys inside `key`, or `None` if it doesn't exist.
pub fn subkeys(root: Root, key: &str) -> Option<Vec<String>> {
    let key = wide(key);
    let mut handle: HKEY = null_mut();
    let mut names = Vec::new();
    // SAFETY: the key handle is checked, used only here, then closed once.
    unsafe {
        if RegOpenKeyExW(root.handle(), key.as_ptr(), 0, KEY_READ, &mut handle) != ERROR_SUCCESS {
            return None;
        }
        // Key names are at most 255 characters.
        let mut buffer = [0u16; 256];
        for index in 0.. {
            let mut length = buffer.len() as u32;
            let status = RegEnumKeyExW(
                handle,
                index,
                buffer.as_mut_ptr(),
                &mut length,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            if status != ERROR_SUCCESS {
                break;
            }
            names.push(String::from_utf16_lossy(&buffer[..length as usize]));
        }
        RegCloseKey(handle);
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_value_every_windows_has() {
        let root = text(
            Root::LocalMachine,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            Some("SystemRoot"),
        )
        .unwrap();
        assert!(root.to_ascii_lowercase().ends_with("windows"), "{root}");
    }

    #[test]
    fn lists_subkeys_and_misses_quietly() {
        let keys = subkeys(Root::LocalMachine, "SOFTWARE").unwrap();
        assert!(keys.iter().any(|key| key.eq_ignore_ascii_case("Microsoft")));
        assert_eq!(
            subkeys(Root::CurrentUser, r"Software\Atelier\Does not exist"),
            None
        );
        assert_eq!(
            text(Root::CurrentUser, r"Software\Atelier\Nope", Some("x")),
            None
        );
    }
}
