//! The main window: custom title bar, and no flash of the wrong theme.

use atelier_core::instance::{first_this_session, wide};
use atelier_core::theme::Theme;
use tauri::webview::PageLoadEvent;
use tauri::window::Color;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
};

use crate::commands::{ANIMATIONS, Database, SETUP_DONE};

/// Lets a second launch find the window that's already open.
const CLASS_NAME: &str = if cfg!(debug_assertions) {
    "AtelierLauncherDev"
} else {
    "AtelierLauncher"
};

// `bg/canvas` from src/styles/tokens.css, shown before the page has painted.
const DARK_CANVAS: Color = Color(0x11, 0x12, 0x14, 0xFF);
const LIGHT_CANVAS: Color = Color(0xF5, 0xF5, 0xF7, 0xFF);

/// Tauri's own defaults, plus a cap on the pictures WebView2 keeps decoded in
/// graphics memory. Without it, scrolling through a large library leaves
/// about 80 MB of covers behind that are no longer on screen; with it, about
/// 30 MB. 32 MB still holds a full 4K screen of covers.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
                            --force-gpu-mem-discardable-limit-mb=32";

/// How many times Atelier starts itself again when its window can't open.
pub const MAX_ATTEMPTS: u32 = 3;

/// WebView2 can't start while a closing copy of Atelier still holds its data
/// folder, which can happen when Atelier is reopened right after closing. Once
/// that fails, WebView2 stays broken for the whole process, so Atelier starts
/// a fresh copy of itself after a pause, then gives up with a message.
pub fn create_or_restart(app: &AppHandle, theme: Theme, attempt: u32) {
    let Err(error) = create(app, theme) else {
        return;
    };
    atelier_core::log::write(&format!(
        "The window couldn't open (attempt {attempt}): {error}"
    ));
    if attempt < MAX_ATTEMPTS {
        let restarted = std::env::current_exe().and_then(|program| {
            std::process::Command::new(program)
                .arg(format!("--attempt={}", attempt + 1))
                .spawn()
        });
        if restarted.is_ok() {
            std::process::exit(0);
        }
    }
    show_error(&format!(
        "Atelier couldn’t open its window.\n\n{error}\n\nIf Atelier was just closed, wait a moment and open it again. If it keeps happening, restarting Windows usually fixes it."
    ));
    std::process::exit(1);
}

/// A plain Windows message box, for when the window itself can't open.
fn show_error(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let text = wide(text);
    let title = wide("Atelier");
    // SAFETY: both strings are null-terminated and outlive the call.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn create(app: &AppHandle, theme: Theme) -> tauri::Result<()> {
    let animations = app
        .state::<Database>()
        .with(|store| store.flag(ANIMATIONS, true))
        .unwrap_or(true);
    // The window closes and opens again around every game, so the intro only
    // plays the first time after signing in to Windows.
    let intro = animations && first_this_session("Intro");
    // Not when the answer can't be read: it couldn't be saved either.
    let setup = app
        .state::<Database>()
        .with(|store| store.flag(SETUP_DONE, false))
        .is_ok_and(|done| !done);
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Atelier")
        .window_classname(CLASS_NAME)
        .inner_size(1280.0, 720.0)
        .min_inner_size(960.0, 600.0)
        .center()
        .decorations(false)
        .background_color(DARK_CANVAS)
        .additional_browser_args(BROWSER_ARGS)
        .initialization_script(format!(
            "window.__ATELIER_THEME__ = '{}'; window.__ATELIER_ANIMATIONS__ = {animations}; \
             window.__ATELIER_INTRO__ = {intro}; window.__ATELIER_SETUP__ = {setup};",
            theme.as_str()
        ))
        // Hidden until the page is ready, so there's no empty window.
        .visible(false)
        .on_page_load(|window, page| {
            if page.event() == PageLoadEvent::Finished {
                let _ = window.show();
                let _ = window.set_focus();
            }
        })
        .build()?;
    paint_background(&window, theme);
    Ok(())
}

/// Colors the area behind the page, visible while the window is being resized.
pub fn paint_background(window: &WebviewWindow, theme: Theme) {
    let light = match theme {
        Theme::Dark => false,
        Theme::Light => true,
        Theme::System => matches!(window.theme(), Ok(tauri::Theme::Light)),
    };
    let _ = window.set_background_color(Some(if light { LIGHT_CANVAS } else { DARK_CANVAS }));
}

/// Brings the window of the copy that's already running to the front.
pub fn focus_running() {
    let class_name = wide(CLASS_NAME);
    // SAFETY: the class name is null-terminated and outlives the calls, and the
    // window handle is checked before it's used.
    unsafe {
        let window = FindWindowW(class_name.as_ptr(), std::ptr::null());
        if window.is_null() {
            return;
        }
        if IsIconic(window) != 0 {
            ShowWindow(window, SW_RESTORE);
        }
        SetForegroundWindow(window);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_identifier_matches_the_tauri_config() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], atelier_core::paths::IDENTIFIER);
    }
}
