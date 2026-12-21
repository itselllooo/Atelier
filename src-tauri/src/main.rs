//! The launcher window.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod covers;
mod details;
mod files;
mod game;
mod helper;
mod launch;
mod library;
mod memory;
mod net;
mod scan;
mod screenshots;
mod secrets;
mod settings;
mod startup;
mod window;

use std::time::Duration;

use atelier_core::instance::Instance;
use atelier_core::playtime::COUNT_PLAYTIME;
use tauri::Manager;

use crate::commands::{Database, SCAN_ON_START, SCANNED_ONCE};

fn main() {
    // Set when Atelier restarted itself because its window couldn't open.
    let attempt = std::env::args()
        .find_map(|arg| arg.strip_prefix("--attempt=")?.parse::<u32>().ok())
        .unwrap_or(1)
        .clamp(1, window::MAX_ATTEMPTS);
    // A restarted copy waits for the one that started it to finish exiting.
    let patience = if attempt > 1 {
        Duration::from_secs(5)
    } else {
        Duration::ZERO
    };
    let Some(_instance) = Instance::acquire("Launcher", patience) else {
        window::focus_running();
        return;
    };
    if attempt > 1 {
        // Gives the earlier copy's WebView2 processes time to close.
        std::thread::sleep(Duration::from_millis(1500));
    }

    let database = Database::open();
    let theme = database.theme();

    tauri::Builder::default()
        .manage(database)
        .manage(scan::Scanner::default())
        .manage(launch::Launches::default())
        .manage(details::Fetcher::default())
        .register_asynchronous_uri_scheme_protocol("cover", |context, request, responder| {
            covers::serve(context.app_handle(), &request, responder);
        })
        .invoke_handler(tauri::generate_handler![
            commands::startup,
            commands::set_theme,
            commands::set_flag,
            commands::memory_in_use,
            commands::analytics,
            library::library_overview,
            library::library_count,
            library::library_page,
            library::refresh_library,
            library::pick_file,
            library::inspect_game_file,
            library::add_game,
            library::remove_game,
            library::find_steam,
            game::open_page,
            game::retry_details,
            game::set_favorite,
            game::set_hidden,
            game::edit_game,
            game::open_folder,
            game::play_history,
            screenshots::screenshots,
            screenshots::open_screenshots_folder,
            game::direct_start,
            game::set_direct_start,
            settings::settings_overview,
            settings::add_library_folder,
            settings::remove_library_folder,
            settings::found_on_pc,
            settings::clear_artwork,
            settings::set_steamgriddb_key,
            settings::set_start_with_windows,
            launch::play,
            launch::stop_waiting,
        ])
        .setup(move |app| {
            window::create_or_restart(app.handle(), theme, attempt);
            helper::follow(app.handle());
            let database = app.state::<Database>();
            if database
                .with(|store| store.flag(COUNT_PLAYTIME, true))
                .unwrap_or(false)
            {
                helper::start();
            }
            let scan_now = database
                .with(|store| {
                    Ok(store.flag(SCAN_ON_START, true)? || !store.flag(SCANNED_ONCE, false)?)
                })
                .unwrap_or(true);
            if scan_now {
                // Asks the stores about new games when it's done.
                scan::start(app.handle());
            } else {
                details::request_rest(app.handle());
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Atelier couldn't start");
}

/// Seconds since 1970, as the database stores times.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

/// Windows' own window handle, for dialogs that belong to the window.
pub fn native_handle(window: &tauri::WebviewWindow) -> Option<windows::Win32::Foundation::HWND> {
    let handle = window.hwnd().ok()?;
    Some(windows::Win32::Foundation::HWND(handle.0 as *mut _))
}
