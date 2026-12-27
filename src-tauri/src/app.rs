//! loyd.gg Overlay from 2.2.0: a Path of Exile 2 app. Started here: the settings file, the icon next to the
//! clock, our updater and the loyd modules (`crate::loyd`). AION 2 and the A2Tools DPS meter are gone (last
//! state: branch `aion-archiv`, tag `aion-final-2.1.54c`); so is Npcap, nothing here reads network traffic.
//!
//! Part of loyd-overlay, originally a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::path::PathBuf;

use tauri::Manager;

use crate::config::settings::Settings;
use crate::logging;
use crate::platform;

/// What every part of the app shares: the settings file.
pub struct AppState {
    pub settings: Settings,
}

/// Quit: the settings saved first.
pub(crate) fn quit_app(app: tauri::AppHandle) {
    flush_settings(&app);
    app.exit(0);
}

fn flush_settings(app: &tauri::AppHandle) {
    if let Some(state) = app.try_state::<AppState>()
        && let Err(error) = state.settings.flush()
    {
        tracing::warn!("Could not save final settings: {error}");
    }
}

pub fn run() {
    logging::logger::init_logging();
    // 2.4.0: without WebView2 no window opens – said once, with „Nochmal versuchen“.
    if !crate::loyd::retry::webview_there() {
        return;
    }
    let context = tauri::generate_context!();
    tauri::Builder::default()
        // Every window asks its browser to keep its memory low.
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                platform::window::lean_memory(webview);
            }
        })
        // One overlay at a time: a second start opens this one.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tracing::info!("A second start: opening this one instead");
            crate::loyd::tray::open(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(crate::loyd::update::plugin())
        .setup(|app| {
            // Native message boxes open over our windows (Windows).
            platform::dialog::set_app(app.handle());
            let app_data_dir = app.path().app_data_dir().unwrap_or_else(|_| PathBuf::from("."));
            let _ = std::fs::create_dir_all(&app_data_dir);
            // The player's data lost (an uninstall with the data, a broken file): back from
            // Dokumente\loyd.gg\Sicherung, before anything below reads it.
            crate::loyd::backup::at_start(&app_data_dir);
            let settings = Settings::new(app_data_dir.clone());
            if settings.get("dpsMeter.debugLoggingEnabled").as_deref() == Some("true") {
                logging::logger::set_debug_enabled(true, &app_data_dir);
            }
            app.manage(AppState { settings });
            crate::loyd::tray::spawn(app.handle());
            crate::loyd::start(app.handle().clone(), app_data_dir);
            Ok(())
        })
        .build(context)
        .expect("error while building the app")
        .run(|app, event| match event {
            // All windows closed: the overlay runs on next to the clock (only "Beenden" quits).
            tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            tauri::RunEvent::Exit => {
                crate::loyd::poe2::save_at_exit();
                flush_settings(app);
            }
            _ => {}
        });
}
