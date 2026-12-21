//! Downloads, through Windows' own HTTP client: it brings its own encryption
//! and proxy settings, so Atelier needs no network library.
//!
//! Only the sources agreed in CLAUDE.md can be reached. That's checked here,
//! for every request, and redirects aren't followed, so nothing a store sends
//! back can point Atelier anywhere else.

use std::ffi::c_void;

use windows::Win32::Networking::WinHttp::{
    ERROR_WINHTTP_AUTO_PROXY_SERVICE_ERROR, ERROR_WINHTTP_CANNOT_CONNECT,
    ERROR_WINHTTP_CONNECTION_ERROR, ERROR_WINHTTP_NAME_NOT_RESOLVED, ERROR_WINHTTP_TIMEOUT,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DECOMPRESSION,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
};
use windows::core::{HSTRING, PCWSTR, w};

const AGENT: &str = concat!("Atelier/", env!("CARGO_PKG_VERSION"));
const CONNECT_MS: i32 = 8_000;
const RECEIVE_MS: i32 = 20_000;
/// gzip and deflate (WINHTTP_DECOMPRESSION_FLAG_ALL, missing from the crate).
const DECOMPRESS: u32 = 3;
/// Nothing Atelier asks for is larger. Stops a bad answer from filling memory.
const MAX_BYTES: usize = 12 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// No connection, or the server can't be reached.
    Offline,
    /// The server asked us to slow down.
    TooMany,
    /// Any other answer than "OK", like 404.
    Status(u32),
    /// Not one of the allowed sources, or an answer that makes no sense.
    Refused,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Offline => write!(f, "no connection"),
            Error::TooMany => write!(f, "too many requests"),
            Error::Status(status) => write!(f, "status {status}"),
            Error::Refused => write!(f, "refused"),
        }
    }
}

/// The metadata sources in CLAUDE.md, and the servers their pictures are on.
fn allowed(host: &str) -> bool {
    matches!(
        host,
        "store.steampowered.com"
            | "api.steampowered.com"
            | "cdn1.epicgames.com"
            | "www.steamgriddb.com"
    ) || host.ends_with(".steamstatic.com")
        || host.ends_with(".steamgriddb.com")
}

/// Splits `https://host/path?query`. Only https, no ports, no user names.
fn split(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-');
    (!host.is_empty() && host.bytes().all(plain)).then_some((host, path))
}

/// Closes a WinHTTP handle when it goes out of scope.
struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> Result<Self, Error> {
        if handle.is_null() {
            Err(last_error())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: this value owns the handle.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn last_error() -> Error {
    network_error(&windows::core::Error::from_thread())
}

fn network_error(error: &windows::core::Error) -> Error {
    // The low 16 bits hold the WinHTTP error number.
    match error.code().0 as u32 & 0xFFFF {
        ERROR_WINHTTP_NAME_NOT_RESOLVED
        | ERROR_WINHTTP_CANNOT_CONNECT
        | ERROR_WINHTTP_CONNECTION_ERROR
        | ERROR_WINHTTP_TIMEOUT
        | ERROR_WINHTTP_AUTO_PROXY_SERVICE_ERROR => Error::Offline,
        _ => Error::Refused,
    }
}

pub fn text(url: &str) -> Result<String, Error> {
    get(url, None).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

pub fn text_with_key(url: &str, key: &str) -> Result<String, Error> {
    get(url, Some(key)).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Downloads a picture, making sure that's what it is.
pub fn picture(url: &str) -> Result<Vec<u8>, Error> {
    let bytes = get(url, None)?;
    if is_picture(&bytes) {
        Ok(bytes)
    } else {
        Err(Error::Refused)
    }
}

/// JPEG, PNG or WebP, by how the file starts.
fn is_picture(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"\x89PNG")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()))
}

fn get(url: &str, key: Option<&str>) -> Result<Vec<u8>, Error> {
    let (host, path) = split(url)
        .filter(|(host, _)| allowed(host))
        .ok_or(Error::Refused)?;
    let host = HSTRING::from(host);
    let path = HSTRING::from(if path.is_empty() { "/" } else { path });
    let headers: Option<Vec<u16>> = key
        // A line break in a key would let it add headers of its own.
        .map(|key| key.chars().filter(|c| !c.is_control()).collect::<String>())
        .map(|key| {
            format!("Authorization: Bearer {key}")
                .encode_utf16()
                .collect()
        });

    // SAFETY: every handle is checked and closed by `Handle`, strings and
    // buffers outlive the calls that use them, and sizes match the buffers.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            &HSTRING::from(AGENT),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        let _ = WinHttpSetTimeouts(session.0, CONNECT_MS, CONNECT_MS, RECEIVE_MS, RECEIVE_MS);
        let connection = Handle::new(WinHttpConnect(session.0, &host, 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        // Without this setting redirects would be followed, so it must work.
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes()),
        )
        .map_err(|_| Error::Refused)?;
        let _ = WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_DECOMPRESSION,
            Some(&DECOMPRESS.to_ne_bytes()),
        );
        WinHttpSendRequest(request.0, headers.as_deref(), None, 0, 0, 0)
            .map_err(|error| network_error(&error))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|error| network_error(&error))?;

        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .map_err(|_| Error::Refused)?;
        match status {
            200 => {}
            429 => return Err(Error::TooMany),
            other => return Err(Error::Status(other)),
        }

        let mut body = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut read,
            )
            .map_err(|error| network_error(&error))?;
            if read == 0 {
                return Ok(body);
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() > MAX_BYTES {
                return Err(Error::Refused);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_agreed_sources_are_allowed() {
        let ok = |url: &str| split(url).is_some_and(|(host, _)| allowed(host));
        assert!(ok(
            "https://store.steampowered.com/api/appdetails?appids=620"
        ));
        assert!(ok("https://shared.akamai.steamstatic.com/a.jpg"));
        assert!(ok("https://cdn1.epicgames.com/item/a.jpg"));
        assert!(!ok("http://store.steampowered.com/"), "not encrypted");
        assert!(!ok("https://example.com/"));
        assert!(!ok("https://steamstatic.com.example.com/a.jpg"));
        assert!(!ok("https://evilsteamstatic.com/a.jpg"));
        assert!(!ok("https://store.steampowered.com@example.com/"));
        assert!(!ok("https://store.steampowered.com:8080/"));
        assert_eq!(get("https://example.com/", None), Err(Error::Refused));
    }

    #[test]
    fn tells_pictures_from_error_pages() {
        assert!(is_picture(&[0xFF, 0xD8, 0xFF, 0xE0]));
        assert!(is_picture(b"RIFF\0\0\0\0WEBPVP8 "));
        assert!(!is_picture(b"<!DOCTYPE html>"));
        assert!(!is_picture(b""));
    }
}
