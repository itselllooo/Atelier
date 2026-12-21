//! Keeps the user's own API keys encrypted in the database. Windows ties the
//! encryption to the signed-in user, so a copy of the file is useless on
//! another account or PC.

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::PCWSTR;

/// Encrypted text, as hexadecimal digits.
pub fn lock(secret: &str) -> Option<String> {
    let sealed = convert(secret.as_bytes(), true)?;
    Some(sealed.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn unlock(locked: &str) -> Option<String> {
    let bytes: Vec<u8> = locked
        .as_bytes()
        .chunks(2)
        .map(|pair| {
            let digits = std::str::from_utf8(pair).ok()?;
            u8::from_str_radix(digits, 16).ok()
        })
        .collect::<Option<_>>()?;
    String::from_utf8(convert(&bytes, false)?).ok()
}

fn convert(input: &[u8], protect: bool) -> Option<Vec<u8>> {
    let source = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(input.len()).ok()?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: Windows only reads `source`, which outlives the call. It
    // allocates the output, which is copied and then freed once.
    unsafe {
        if protect {
            CryptProtectData(
                &source,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &source,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
        .ok()?;
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(output.pbData.cast())));
        Some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_come_back_and_are_not_readable() {
        let locked = lock("sample-key-ü").unwrap();
        assert!(!locked.contains("sample"));
        assert_eq!(unlock(&locked).as_deref(), Some("sample-key-ü"));
        assert_eq!(unlock("00ff"), None);
        assert_eq!(unlock("not hex"), None);
    }
}
