//! A stand-in for a game, to test with: an empty window that closes by itself.
//!
//! `cargo build -p atelier-helper --example stand-in-game`, copy the program
//! into a made-up game folder and run it with the number of seconds to stay
//! open. Never test with real games.

#![windows_subsystem = "windows"]

use std::ptr::null_mut;

use atelier_core::instance::wide;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, SetTimer, WM_CLOSE, WM_DESTROY, WM_TIMER,
    WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

unsafe extern "system" fn handle(
    window: windows_sys::Win32::Foundation::HWND,
    message: u32,
    w: windows_sys::Win32::Foundation::WPARAM,
    l: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    // SAFETY: only forwards what Windows sent for this window.
    unsafe {
        match message {
            WM_TIMER => DefWindowProcW(window, WM_CLOSE, 0, 0),
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(window, message, w, l),
        }
    }
}

fn main() {
    let seconds: u32 = std::env::args()
        .nth(1)
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or(120);
    let class = wide("AtelierStandInGame");
    let title = wide("Stand-in game");
    // SAFETY: the class and title outlive the window, and the loop ends with it.
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let mut description: WNDCLASSW = std::mem::zeroed();
        description.lpfnWndProc = Some(handle);
        description.hInstance = instance;
        description.lpszClassName = class.as_ptr();
        RegisterClassW(&description);
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            480,
            270,
            null_mut(),
            null_mut(),
            instance,
            std::ptr::null(),
        );
        SetForegroundWindow(window);
        SetTimer(window, 1, seconds.saturating_mul(1000), None);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}
