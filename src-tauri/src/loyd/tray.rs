//! The icon next to the clock: "Öffnen", "Mit
//! Windows starten" (a tick, off by default), Settings, "Beenden". A click on
//! the icon opens too. Closing a window only hides it: the overlay runs on
//! here and comes back when a game starts or from this menu. The first time
//! a window is closed, a short note says so.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use tauri::Manager;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use crate::app::AppState;

/// The setting: the first close was explained.
const EXPLAINED_KEY: &str = "loyd.closeExplained";
/// The value under Windows' Run key, and the argument it starts with.
const RUN_VALUE: &str = "loyd.gg Overlay";
pub const AUTOSTART_ARG: &str = "--autostart";

fn lang(app: &tauri::AppHandle) -> String {
    app.try_state::<AppState>()
        .and_then(|s| s.settings.get("dpsMeter.language"))
        .filter(|l| ["de", "en", "fr"].contains(&l.as_str()))
        .unwrap_or_else(|| "de".into())
}

/// The menu's texts: open, start with Windows, settings, quit.
pub fn labels(lang: &str) -> [&'static str; 4] {
    match lang {
        "en" => ["Open", "Start with Windows", "Settings", "Quit"],
        "fr" => ["Ouvrir", "Démarrer avec Windows", "Paramètres", "Quitter"],
        _ => ["Öffnen", "Mit Windows starten", "Einstellungen", "Beenden"],
    }
}

/// The note the first close shows.
pub fn close_note(lang: &str) -> (&'static str, &'static str) {
    match lang {
        "en" => ("loyd.gg Overlay keeps running", "The overlay keeps running at the bottom right (next to the clock) and appears as soon as you start Path of Exile 2.\n\nTo quit it: right-click the icon there → Quit."),
        "fr" => ("loyd.gg Overlay continue", "L’overlay continue en bas à droite (près de l’horloge) et apparaît dès que tu lances Path of Exile 2.\n\nPour le quitter : clic droit sur l’icône → Quitter."),
        _ => ("loyd.gg Overlay läuft weiter", "Das Overlay läuft unten rechts (neben der Uhr) weiter und erscheint, sobald du Path of Exile 2 startest.\n\nZum Beenden: dort Rechtsklick auf das Symbol → Beenden."),
    }
}

pub fn menu(app: &tauri::AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let t = labels(&lang(app));
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "loyd-open", t[0], true, None::<&str>)?,
            &CheckMenuItem::with_id(app, "loyd-autostart", t[1], true, autostart_on(), None::<&str>)?,
            &MenuItem::with_id(app, "settings", t[2], true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", t[3], true, None::<&str>)?,
        ],
    )
}

/// Adds the icon next to the clock (2.2.0: was A2Tools' tray.rs).
pub fn spawn(app: &tauri::AppHandle) {
    let Some(icon) = app.default_window_icon().cloned() else { return };
    let built = menu(app).and_then(|menu| {
        TrayIconBuilder::with_id(TRAY_ID)
            .icon(icon)
            // A test build says so (TEST-29: it needs "Beenden" too).
            .tooltip(if test_instance(app) { "loyd.gg Overlay – TESTVERSION" } else { "loyd.gg Overlay" })
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, e| event(app, e.id().as_ref()))
            .on_tray_icon_event(|tray, e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                    open(tray.app_handle());
                }
            })
            .build(app)
    });
    if let Err(e) = built {
        tracing::warn!("Tray: could not add the icon: {e}");
    }
}

/// The menu again, in the language just chosen.
pub fn relabel(app: &tauri::AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// A menu entry chosen.
pub fn event(app: &tauri::AppHandle, id: &str) {
    match id {
        "loyd-open" => open(app),
        "settings" => crate::loyd::settings::open(app),
        "quit" => crate::app::quit_app(app.clone()),
        // The Store package: Windows' own startup list (its StartupTask, 2.1.34).
        "loyd-autostart" if crate::loyd::store::is_store() => {
            let _ = tauri_plugin_opener::open_url(crate::loyd::store::STARTUP_SETTINGS, None::<&str>);
        }
        "loyd-autostart" => {
            let on = !autostart_on();
            if let Err(e) = set_autostart(on) {
                crate::loyd::diag::line(&format!("autostart not changed: {e}"));
            }
            relabel(app);
        }
        _ => {}
    }
}

/// "Öffnen" and a click on the icon: the view of the game running, else the
/// start page.
pub fn open(app: &tauri::AppHandle) {
    crate::loyd::games::open_from_tray(app);
}

/// The tray icon's id.
const TRAY_ID: &str = "loyd-tray";

/// 2.1.34: a test build – its own identifier ending in ".test".
pub fn test_instance(app: &tauri::AppHandle) -> bool {
    is_test_identifier(&app.config().identifier)
}

pub fn is_test_identifier(id: &str) -> bool {
    id.ends_with(".test")
}

/// 2.1.34 (TEST-24: ghost icons by the clock): the icon away before the
/// app is ended from outside its own quit – the update's installer ends it
/// at once, which left the icon behind until the mouse passed over it.
pub fn remove_icon(app: &tauri::AppHandle) {
    if let Some(t) = app.tray_by_id(TRAY_ID) {
        let _ = t.set_visible(false);
    }
    let _ = app.remove_tray_by_id(TRAY_ID);
}

/// A window was closed (hidden): the first time, say where the overlay is.
pub fn closed(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else { return };
    if state.settings.get(EXPLAINED_KEY).as_deref() == Some("true") {
        return;
    }
    state.settings.set(EXPLAINED_KEY, "true");
    let (title, text) = close_note(&lang(app));
    // In our own dark window (TEST-11: a white Windows box).
    crate::loyd::guide::show_note(title.to_string(), text.to_string());
}

#[cfg(windows)]
pub fn message(title: &str, text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW};
    use windows::core::HSTRING;
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title), MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND);
    }
}

#[cfg(not(windows))]
pub fn message(_title: &str, _text: &str) {}

/// Started by Windows at sign-in (the Run key), not by the player.
pub fn started_by_windows() -> bool {
    std::env::args().any(|a| a == AUTOSTART_ARG)
}

/// The Run key's command for this program.
pub fn run_command(exe: &std::path::Path) -> String {
    format!("\"{}\" {AUTOSTART_ARG}", exe.display())
}

#[cfg(windows)]
fn reg(args: &[&str]) -> std::io::Result<std::process::Output> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg").args(args).creation_flags(CREATE_NO_WINDOW).output()
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(windows)]
pub fn autostart_on() -> bool {
    reg(&["query", RUN_KEY, "/v", RUN_VALUE]).is_ok_and(|o| o.status.success())
}

#[cfg(windows)]
pub fn set_autostart(on: bool) -> Result<(), String> {
    let out = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        reg(&["add", RUN_KEY, "/v", RUN_VALUE, "/t", "REG_SZ", "/d", &run_command(&exe), "/f"])
    } else {
        reg(&["delete", RUN_KEY, "/v", RUN_VALUE, "/f"])
    }
    .map_err(|e| e.to_string())?;
    out.status.success().then_some(()).ok_or_else(|| String::from_utf8_lossy(&out.stderr).trim().to_string())
}

#[cfg(not(windows))]
pub fn autostart_on() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_autostart(_on: bool) -> Result<(), String> {
    Err("Windows only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builds_are_known_by_their_identifier() {
        assert!(is_test_identifier("gg.loyd.overlay.test"));
        assert!(!is_test_identifier("gg.loyd.overlay"));
        assert!(!is_test_identifier("loyd.gg.loyd.gg"), "the Store package");
    }

    #[test]
    fn texts_in_three_languages_and_the_run_command() {
        for l in ["de", "en", "fr"] {
            assert!(labels(l).iter().all(|x| !x.is_empty()));
            assert!(!close_note(l).1.is_empty());
        }
        assert_eq!(labels("xx")[0], "Öffnen", "German by default");
        assert_eq!(run_command(std::path::Path::new(r"C:\P\loyd-overlay.exe")), "\"C:\\P\\loyd-overlay.exe\" --autostart");
    }
}
