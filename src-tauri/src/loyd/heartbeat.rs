//! 2.1.47: the app's sign of life for loyd.gg (APP-LEBENSZEICHEN.md of the loyd.gg project): while the
//! app runs, every 5 minutes a small POST to `https://loyd.gg/api/v1/lebenszeichen` – the app's
//! version, how it was installed (Store / GitHub), which game runs. Nothing else: no id, no random
//! number, no name, no path. Once after a new install ("install") and once after an update ("update"),
//! known from the last version started (kept in our own settings, never sent).
//!
//! Never blocks, never retries, never shows an error; a missed beat (the PC asleep) is not made up.
//! Off with Settings → "Anonymes Lebenszeichen an loyd.gg" (`KEY` = "false"), or from loyd.gg
//! (app-config "aus": "lebenszeichen").
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub const URL: &str = "https://loyd.gg/api/v1/lebenszeichen";
/// Settings: on unless "false".
pub const KEY: &str = "loyd.heartbeat";
/// The version started last (ours, never sent).
pub const LAST_KEY: &str = "loyd.lastVersion";
pub const EVERY_SECS: u64 = 300;
/// loyd.gg's emergency switch name (remote.rs).
pub const OFF: &str = "lebenszeichen";

/// How the app was installed: the Store package, else the setup from GitHub/loyd.gg.
pub fn source() -> &'static str {
    if crate::loyd::store::is_store() { "store" } else { "github" }
}

/// The game running now: "poe2", "aion2", else "keins".
pub fn game_now() -> &'static str {
    match crate::loyd::games::running_now() {
        Some(g) if g == crate::loyd::games::POE2 => "poe2",
        Some(g) if g == crate::loyd::games::AION2 => "aion2",
        _ => "keins",
    }
}

/// The body, exactly as loyd.gg's format wants it (no further fields).
pub fn body(version: &str, source: &str, game: &str, event: &str) -> Value {
    json!({ "format": "loyd-app-lebenszeichen", "version": 1, "app": version, "quelle": source, "spiel": game, "ereignis": event })
}

/// "install", "update" or none, from the version started last; `others`: the app has settings already
/// (an install from before 2.1.47 counts as an update).
pub fn event_of(last: Option<&str>, me: &str, others: bool) -> Option<&'static str> {
    match last {
        None if others => Some("update"),
        None => Some("install"),
        Some(l) if crate::loyd::remote::older(l, me) => Some("update"),
        _ => None,
    }
}

fn setting(dir: &Path, key: &str) -> Option<String> {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get(key).and_then(Value::as_str).map(str::to_string))
}

fn on(dir: &Path) -> bool {
    setting(dir, KEY).as_deref() != Some("false") && !crate::loyd::remote::off(OFF)
}

/// Before anything writes into the folder (loyd::start, before guide::init): an install from before –
/// the guide's file or a played run there (settings.json alone is written by every first start).
pub fn existing_install(dir: &Path) -> bool {
    [crate::loyd::guide::FILE, "poe2-run.json", "poe2-progress.json", "personal_bests.json", "character_sheets.json"].iter().any(|f| dir.join(f).exists())
}

/// Started once (loyd::start): the first beat soon after the start, then every 5 minutes.
pub fn start(app: tauri::AppHandle, dir: PathBuf, existing: bool) {
    // A test build (its folder ends in ".test") or a measuring build never counts.
    if dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".test")) || std::env::var_os("LOYD_NO_DOWNLOAD").is_some() {
        return;
    }
    let me = app.package_info().version.to_string();
    std::thread::Builder::new()
        .name("loyd-heartbeat".into())
        .spawn(move || {
            // A moment after the start: the settings are there, the game known.
            std::thread::sleep(std::time::Duration::from_secs(15));
            // install / update: once, from the version started last.
            let event = event_of(setting(&dir, LAST_KEY).as_deref(), &me, existing);
            if setting(&dir, LAST_KEY).as_deref() != Some(me.as_str()) {
                set_last(&app, &me);
            }
            if on(&dir) {
                if let Some(e) = event {
                    send(&body(&me, source(), game_now(), e), &me);
                }
            }
            let mut next = std::time::Instant::now();
            loop {
                if std::time::Instant::now() >= next {
                    if on(&dir) {
                        send(&body(&me, source(), game_now(), "lebenszeichen"), &me);
                    }
                    // A fixed beat; after sleep the next one is simply the next, nothing made up.
                    next = std::time::Instant::now() + std::time::Duration::from_secs(EVERY_SECS);
                }
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
        })
        .ok();
}

fn set_last(app: &tauri::AppHandle, me: &str) {
    use tauri::Manager;
    if let Some(state) = app.try_state::<crate::app::AppState>() {
        state.settings.set(LAST_KEY, me);
    }
}

#[cfg(feature = "loyd-net")]
fn send(body: &Value, me: &str) {
    let ua = format!("loyd-overlay/{me}");
    let text = body.to_string();
    if text.len() > 1000 {
        return;
    }
    let r: Result<u16, String> = tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(10)).user_agent(ua).build().map_err(|e| e.to_string())?;
        let resp = client.post(URL).header("Content-Type", "application/json").body(text).send().await.map_err(|e| e.without_url().to_string())?;
        Ok(resp.status().as_u16())
    });
    if let Ok(s) = r.as_ref() {
        if *s != 204 {
            crate::loyd::diag::line(&format!("heartbeat: {s}"));
        }
    }
}

#[cfg(not(feature = "loyd-net"))]
fn send(_body: &Value, _me: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_is_exactly_loyd_ggs_format() {
        let b = body("2.1.47", "github", "poe2", "lebenszeichen");
        let keys: Vec<&String> = b.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["app", "ereignis", "format", "quelle", "spiel", "version"], "no further fields – no id, no name");
        assert_eq!((b["format"].as_str(), b["version"].as_u64()), (Some("loyd-app-lebenszeichen"), Some(1)));
        assert!(b.to_string().len() < 1000);
        assert!(["store", "github"].contains(&source()));
        assert!(["poe2", "aion2", "keins"].contains(&game_now()));
    }

    #[test]
    fn install_and_update_once() {
        assert_eq!(event_of(None, "2.1.47", false), Some("install"), "a new install");
        assert_eq!(event_of(None, "2.1.47", true), Some("update"), "2.1.46 or older had no entry, but settings");
        assert_eq!(event_of(Some("2.1.46"), "2.1.47", true), Some("update"));
        assert_eq!(event_of(Some("2.1.47"), "2.1.47", true), None, "the same version: nothing");
        assert_eq!(event_of(Some("2.1.48"), "2.1.47", true), None, "older again: nothing");
    }
}
