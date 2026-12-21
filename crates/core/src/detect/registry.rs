//! Reading the Windows registry.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_CREATED_NEW_KEY,
    REG_OPTION_VOLATILE, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteKeyValueW, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
    RegSetKeyValueW,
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

pub fn number(root: Root, key: &str, name: &str) -> Option<u32> {
    let (key, name) = (wide(key), wide(name));
    let mut value = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: both names are null-terminated, and the buffer is as large as
    // the size passed in.
    let status = unsafe {
        RegGetValueW(
            root.handle(),
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut bytes,
        )
    };
    (status == ERROR_SUCCESS).then_some(value)
}

/// The start of a binary value, at most 16 bytes.
pub fn bytes(root: Root, key: &str, name: &str) -> Option<Vec<u8>> {
    let (key, name) = (wide(key), wide(name));
    let mut buffer = [0u8; 16];
    let mut length = buffer.len() as u32;
    // SAFETY: both names are null-terminated, and the buffer is as large as
    // the size passed in.
    let status = unsafe {
        RegGetValueW(
            root.handle(),
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut length,
        )
    };
    (status == ERROR_SUCCESS).then(|| buffer[..length as usize].to_vec())
}

/// Writes a text value, creating the key if needed.
pub fn set_text(root: Root, key: &str, name: &str, value: &str) -> bool {
    let (key, name, value) = (wide(key), wide(name), wide(value));
    // SAFETY: all three are null-terminated and outlive the call, and the size
    // is the value's own.
    unsafe {
        RegSetKeyValueW(
            root.handle(),
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            size_of_val(value.as_slice()) as u32,
        ) == ERROR_SUCCESS
    }
}

/// Creates an empty key that Windows keeps in memory and forgets when the user
/// signs out. False if it was already there.
pub fn create_until_sign_out(root: Root, key: &str) -> bool {
    let key = wide(key);
    let mut handle: HKEY = null_mut();
    let mut outcome = 0;
    // SAFETY: the name is null-terminated and outlives the call, and the
    // handle is only closed when the call gave one.
    unsafe {
        let status = RegCreateKeyExW(
            root.handle(),
            key.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_VOLATILE,
            KEY_READ,
            std::ptr::null(),
            &mut handle,
            &mut outcome,
        );
        if status != ERROR_SUCCESS {
            return false;
        }
        RegCloseKey(handle);
    }
    outcome == REG_CREATED_NEW_KEY
}

/// Removes one value. True if it's gone, also when it was never there.
pub fn remove(root: Root, key: &str, name: &str) -> bool {
    let (wide_key, wide_name) = (wide(key), wide(name));
    // SAFETY: both names are null-terminated and outlive the call.
    let status =
        unsafe { RegDeleteKeyValueW(root.handle(), wide_key.as_ptr(), wide_name.as_ptr()) };
    status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND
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
    fn writes_and_removes_its_own_values() {
        let key = format!(r"Software\Atelier test {}", std::process::id());
        assert!(set_text(Root::CurrentUser, &key, "a", "Données ゲーム"));
        assert_eq!(
            text(Root::CurrentUser, &key, Some("a")).as_deref(),
            Some("Données ゲーム")
        );
        assert_eq!(number(Root::CurrentUser, &key, "a"), None, "not a number");
        assert!(remove(Root::CurrentUser, &key, "a"));
        assert!(remove(Root::CurrentUser, &key, "a"), "already gone");
        assert_eq!(text(Root::CurrentUser, &key, Some("a")), None);
        // SAFETY: the name is null-terminated and outlives the call.
        unsafe {
            windows_sys::Win32::System::Registry::RegDeleteKeyW(
                HKEY_CURRENT_USER,
                wide(&key).as_ptr(),
            );
        }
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
