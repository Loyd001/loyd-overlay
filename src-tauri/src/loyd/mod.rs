//! loyd.gg Overlay's own additions to the A2Tools meter. They run beside the
//! A2Tools code and use only its public interfaces (`DataStorage`,
//! `NpcLookup`), so the parser stays as upstream has it.
//!
//! - `identity`: AION 2, your name and missed dummies when started after login
//! - `diag`: `loyd-diagnose.log`, what was decided and why
//! - `poe2`: the Path of Exile 2 module (campaign splits, deaths; Client.txt)
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

pub mod aion_keys;
pub mod aion_s2;
pub mod backup;
pub mod diag;
pub mod discord;
pub mod games;
pub mod live;
// loyd-overlay 2.1.51: „🟢 X nutzen gerade die loyd.gg-App“ im Funktionen-Menü.
pub mod players;
pub mod remote;
pub mod guide;
pub mod store;
// loyd-overlay: 2.1.47 – the anonymous sign of life for loyd.gg (APP-LEBENSZEICHEN.md).
pub mod heartbeat;
#[cfg(test)]
mod i18n_check;
#[cfg(test)]
mod tips_check;
#[cfg(test)]
mod icons_check;
pub mod identity;
// 2.1.54: the AION 2 meter picks its mode itself, the pause until a new fight as set.
pub mod meter_auto;
pub mod name_gaps;
pub mod mouse;
pub mod npcap;
pub mod tray;
pub mod update;
pub mod poe2;
// 2.1.39: words never shown ("Bann").
pub mod words;

/// 2.1.50: this start is a new install's first (nothing of ours in the folder before it).
static NEW_INSTALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn new_install() -> bool {
    NEW_INSTALL.load(std::sync::atomic::Ordering::Relaxed)
}

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::combat::data_storage::DataStorage;
use crate::i18n::lookup::NpcLookup;

/// Started once the storage exists (app.rs).
pub fn start(app: tauri::AppHandle, app_data_dir: PathBuf, storage: Arc<DataStorage>, npcs: Arc<NpcLookup>) {
    diag::init(&app_data_dir);
    note_app_dir(&app_data_dir);
    // 2.1.47: an install from before, known before the guide writes its file.
    let existing = heartbeat::existing_install(&app_data_dir);
    NEW_INSTALL.store(!existing, std::sync::atomic::Ordering::Relaxed);
    backup::start(app_data_dir.clone());
    guide::init(&app_data_dir, &app.package_info().version.to_string());
    let dir = app_data_dir.clone();
    let meter_app = app.clone();
    std::thread::Builder::new()
        .name("loyd".into())
        .spawn(move || {
            let mut identity = identity::Identity::new(&dir);
            let mut auto = meter_auto::Auto::default();
            loop {
                std::thread::sleep(Duration::from_secs(1));
                identity.tick(&storage, &npcs);
                // 2.1.53: Aion Season 2 – your class and combat power as the game said last (never a panic
                // when a patch changes the packets: only read here).
                let me = storage.local_profile();
                aion_s2::note_me(me.name, me.class.map(|c| format!("{c:?}")), me.combat_power);
                // 2.1.54: the meter's mode by what you hit; the page follows (loydMeter.js).
                if let Some(mode) = auto.tick(&dir, &storage, crate::clock::now_ms()) {
                    use tauri::Emitter;
                    let _ = meter_app.emit("loyd-meter-mode", serde_json::json!({ "mode": mode }));
                }
            }
        })
        .ok();
    update::start(app.clone());
    // 2.1.34: the Store package next to the loyd.gg version: "eine reicht", once.
    if store::is_store() {
        let dir = app_data_dir.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(20));
            let told = dir.join("loyd-store-twice-told");
            let lang = std::fs::read_to_string(dir.join("settings.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["dpsMeter.language"].as_str().map(str::to_string)).unwrap_or_else(|| "de".into());
            if let Some((title, text)) = store::at_start(&lang, told.exists()) {
                let _ = std::fs::write(&told, b"1");
                guide::show_note(title.to_string(), text.to_string());
            }
        });
    }
    discord::start(app_data_dir.clone());
    aion_s2::start(app_data_dir.clone());
    live::start(app_data_dir.clone());
    heartbeat::start(app.clone(), app_data_dir.clone(), existing);
    poe2::start(app, app_data_dir);
    diag::line("loyd start: done");
}

/// 2.1.37b (TEST-29: the test build, started by hand, took the player's own
/// safety copy from Dokumenteloyd.ggSicherung – no first-start questions, the
/// player's data in the test): a test build (its folder ends in ".test") keeps
/// what it would put in Dokumenteloyd.gg in its own folder instead.
static TEST_DOCS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Called with the app's folder before anything uses Dokumenteloyd.gg.
pub fn note_app_dir(app_dir: &std::path::Path) {
    if let Some(d) = test_docs_for(app_dir, std::env::var_os("LOYD_DOCS_DIR").is_some()) {
        let _ = TEST_DOCS.set(d);
    }
}

/// A test build's own stand-in for Dokumente (its folder ends in ".test"); none
/// for the real app, or when a test run names one itself (`LOYD_DOCS_DIR`).
pub fn test_docs_for(app_dir: &std::path::Path, env_set: bool) -> Option<PathBuf> {
    let test = app_dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".test"));
    (test && !env_set).then(|| app_dir.join("Dokumente-Test"))
}

#[cfg(test)]
mod docs_tests {
    /// TEST-29: the test build took the player's own safety copy – never again.
    #[test]
    fn a_test_build_never_uses_the_players_documents() {
        let test = std::path::Path::new("C:/Users/x/AppData/Roaming/gg.loyd.overlay.test");
        assert_eq!(super::test_docs_for(test, false), Some(test.join("Dokumente-Test")));
        assert_eq!(super::test_docs_for(test, true), None, "the test run names its own folder");
        assert_eq!(super::test_docs_for(std::path::Path::new("C:/Users/x/AppData/Roaming/gg.loyd.overlay"), false), None, "the real app: the real Documents");
        assert_eq!(super::test_docs_for(std::path::Path::new("C:/Users/x/AppData/Local/Packages/loyd.gg_x/LocalCache/Roaming/loyd.gg.loyd.gg"), false), None, "the Store package");
    }
}

/// Where Dokumenteloyd.gg's files go (safety copies, recaps, the area file):
/// the player's Documents folder – a test build's own folder (`note_app_dir`).
pub fn own_documents_dir() -> Option<PathBuf> {
    match TEST_DOCS.get() {
        Some(d) => Some(d.clone()),
        None => documents_dir(),
    }
}

/// The player's Documents folder (Dokumente): the launch-day area file and
/// the safety copies go there.
/// `LOYD_DOCS_DIR` set (a test instance with its own data folder): there
/// instead, so a test never touches the player's backups or files.
#[cfg(windows)]
pub fn documents_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("LOYD_DOCS_DIR") {
        return Some(PathBuf::from(d));
    }
    use windows::Win32::UI::Shell::{FOLDERID_Documents, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Documents, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

#[cfg(not(windows))]
pub fn documents_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents"))
}
