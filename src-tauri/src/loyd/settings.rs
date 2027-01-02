//! 2.2.0: the settings window. Until 2.1.54 the settings were a page of the A2Tools meter; with AION 2 gone it is
//! our own page (`settings.html`), served like the other windows by the app's own small web server on this PC
//! (`poe2/server.rs`, 127.0.0.1, with the page's token). Same settings keys as before, so nothing a player set is
//! lost; old AION 2 keys stay in settings.json untouched and are simply not read any more.
//!
//! Part of loyd-overlay, originally a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::sync::OnceLock;

use serde_json::{Value, json};
use tauri::Manager;

pub const LABEL: &str = "loyd-settings";
pub const PAGE: &str = include_str!("settings.html");
/// GPL-3.0 §4: a copy of the licence goes along with the program – built in, shown by "GPL-3.0 lesen".
pub const LICENSE: &str = include_str!("../../../LICENSE");
const DE: &str = include_str!("../../../src/data/i18n/loyd/de.json");
const EN: &str = include_str!("../../../src/data/i18n/loyd/en.json");
const FR: &str = include_str!("../../../src/data/i18n/loyd/fr.json");

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
static PORT: OnceLock<u16> = OnceLock::new();

/// Called once the web server runs (poe2/mod.rs).
pub fn init(app: &tauri::AppHandle, port: u16) {
    let _ = APP.set(app.clone());
    let _ = PORT.set(port);
}

/// Settings of AION 2 from 2.1.54 and before ("loyd.meter.…", the AION 2 tile): kept in the file, never shown.
fn old_aion(key: &str) -> bool {
    key.starts_with("loyd.meter.") || key.starts_with("loyd.games.aion2.")
}

/// A key the page may set: ours ("loyd.…") and the language.
pub fn may_set(key: &str) -> bool {
    (key.starts_with("loyd.") && key.len() < 80 && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_'))
        || key == "dpsMeter.language"
}

/// The texts of the page's language (de, en, fr; German else).
pub fn texts(lang: &str) -> Value {
    serde_json::from_str(match lang {
        "en" => EN,
        "fr" => FR,
        _ => DE,
    })
    .unwrap_or_default()
}

/// What the page shows: the language, its texts, every setting of ours (never a secret: only whether one is set).
pub fn state(all: &std::collections::HashMap<String, String>, lang: &str, version: &str, log: Option<String>) -> Value {
    let mut values = serde_json::Map::new();
    let mut secrets = serde_json::Map::new();
    for (k, v) in all.iter().filter(|(k, _)| may_set(k) && !old_aion(k)) {
        if crate::loyd::backup::is_secret(k) {
            secrets.insert(k.clone(), json!(!v.is_empty()));
        } else {
            values.insert(k.clone(), json!(v));
        }
    }
    json!({
        "lang": lang,
        "texts": texts(lang),
        "values": values,
        "secrets": secrets,
        "version": version,
        "store": crate::loyd::store::is_store(),
        "log": log,
        "autostart": crate::loyd::tray::autostart_on(),
    })
}

/// Opens the settings window (or brings it to the front).
pub fn open(app: &tauri::AppHandle) {
    let Some(port) = PORT.get() else {
        crate::loyd::diag::line("settings: the web server is not running");
        return;
    };
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let Ok(url) = format!("http://127.0.0.1:{port}/settings").parse() else { return };
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
    // Our own dark header (settings.html), no white Windows title bar.
    .decorations(false)
    .shadow(true)
    .title("loyd.gg Overlay – Einstellungen")
    .inner_size(820.0, 640.0)
    .min_inner_size(560.0, 420.0)
    .resizable(true)
    .center()
    .build();
    match built {
        Ok(w) => {
            if let Some(dir) = crate::loyd::poe2::app_dir() {
                let kept: Option<(i32, i32)> =
                    std::fs::read_to_string(dir.join("settings-window.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
                let screens: Vec<(i32, i32, i32, i32)> = w
                    .available_monitors()
                    .unwrap_or_default()
                    .iter()
                    .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
                    .collect();
                if let Some(k) = kept
                    && crate::loyd::poe2::place_on_screen(Some(k), &screens) == k
                {
                    let _ = w.set_position(tauri::PhysicalPosition::new(k.0, k.1));
                }
            }
            let _ = w.set_focus();
        }
        Err(e) => crate::loyd::diag::line(&format!("settings: not created: {e}")),
    }
}

/// The page's header: drag the window, close it.
pub fn op(what: &str) {
    let Some(app) = APP.get() else { return };
    let Some(w) = app.get_webview_window(LABEL) else { return };
    match what {
        "drag" => {
            std::thread::spawn(move || crate::loyd::poe2::drag_follow(&w, Some("settings-window.json")));
        }
        "close" => {
            let _ = w.close();
        }
        // "Über": the licence as built in (served by the app), the source on GitHub.
        "open:gpl" => {
            if let Some(port) = PORT.get() {
                let _ = tauri_plugin_opener::open_url(format!("http://127.0.0.1:{port}/license"), None::<&str>);
            }
        }
        o if o.starts_with("open:") => {
            if let Some(url) = link(&o["open:".len()..]) {
                let _ = tauri_plugin_opener::open_url(url, None::<&str>);
            }
        }
        "autostart" if crate::loyd::store::is_store() => {
            let _ = tauri_plugin_opener::open_url(crate::loyd::store::STARTUP_SETTINGS, None::<&str>);
        }
        "autostart" => {
            if let Err(e) = crate::loyd::tray::set_autostart(!crate::loyd::tray::autostart_on()) {
                crate::loyd::diag::line(&format!("autostart not changed: {e}"));
            }
            crate::loyd::tray::relabel(app);
        }
        // 2.4.0: „App beenden“. A moment later, so the page still gets its answer.
        "quit" => {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(200));
                crate::app::quit_app(app);
            });
        }
        _ => {}
    }
}

/// The links under "Über": the source code and the licence (GPL-3.0 §5d, §6).
pub fn link(name: &str) -> Option<&'static str> {
    match name {
        "source" => Some("https://github.com/Loyd001/loyd-overlay"),
        "gpl" => Some("https://www.gnu.org/licenses/gpl-3.0.html"),
        _ => None,
    }
}

/// The settings of this app now (the settings file as kept in memory).
pub fn all_settings() -> std::collections::HashMap<String, String> {
    APP.get()
        .and_then(|a| a.try_state::<crate::app::AppState>().map(|s| s.settings.get_all()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_sets_only_our_keys_and_the_language() {
        assert!(may_set("loyd.poe2.itemCheck"));
        assert!(may_set("loyd.poe2.key.priceCheck"));
        assert!(may_set("dpsMeter.language"));
        assert!(!may_set("dpsMeter.runAsAdmin"), "an old A2Tools key");
        assert!(!may_set("window.x"));
        assert!(!may_set("loyd.a b"), "only plain keys");
    }

    #[test]
    fn a_secret_is_never_sent_to_the_page() {
        let all: std::collections::HashMap<String, String> = [
            ("loyd.poe2.streamerKey", "geheim"),
            ("loyd.poe2.itemCheck", "true"),
            ("dpsMeter.language", "fr"),
            // Settings of AION 2 from 2.1.53 and before: still in the file, never read, never shown.
            ("dpsMeter.trainSelectionMode", "all"),
            ("loyd.meter.autoMode", "true"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let s = state(&all, "fr", "2.2.0", None);
        let text = s.to_string();
        assert!(!text.contains("geheim"));
        assert_eq!(s["secrets"]["loyd.poe2.streamerKey"], json!(true));
        assert_eq!(s["values"]["loyd.poe2.itemCheck"], json!("true"));
        assert!(s["values"].get("dpsMeter.trainSelectionMode").is_none());
        assert!(s["values"].get("loyd.meter.autoMode").is_none(), "old AION 2 settings are not shown");
        assert_eq!(s["texts"]["loyd"]["about"], json!("À propos"));
    }

    #[test]
    fn about_links_only_to_three_pages() {
        assert_eq!(link("source"), Some("https://github.com/Loyd001/loyd-overlay"));
        assert_eq!(link("a2tools"), None, "2.2.0: named in the legal line, no button");
        assert!(link("gpl").is_some());
        assert_eq!(link("https://example.com"), None);
    }

    #[test]
    fn the_licence_text_is_built_in() {
        assert!(LICENSE.contains("GNU GENERAL PUBLIC LICENSE") && LICENSE.contains("Version 3, 29 June 2007"));
        assert!(LICENSE.contains("A2Tools DPS Meter"), "the notice of where the code comes from stays");
    }

    #[test]
    fn texts_in_three_languages() {
        for l in ["de", "en", "fr"] {
            assert!(texts(l)["loyd"]["games"].is_object(), "{l}");
        }
        assert_eq!(texts("xx"), texts("de"), "German by default");
    }
}
