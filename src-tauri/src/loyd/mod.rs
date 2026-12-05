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
pub mod backup;
pub mod diag;
pub mod discord;
pub mod games;
pub mod live;
pub mod remote;
pub mod guide;
pub mod store;
#[cfg(test)]
mod i18n_check;
#[cfg(test)]
mod tips_check;
pub mod identity;
pub mod mouse;
pub mod npcap;
pub mod tray;
pub mod update;
pub mod poe2;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::combat::data_storage::DataStorage;
use crate::i18n::lookup::NpcLookup;

/// Started once the storage exists (app.rs).
pub fn start(app: tauri::AppHandle, app_data_dir: PathBuf, storage: Arc<DataStorage>, npcs: Arc<NpcLookup>) {
    diag::init(&app_data_dir);
    backup::start(app_data_dir.clone());
    guide::init(&app_data_dir, &app.package_info().version.to_string());
    let dir = app_data_dir.clone();
    std::thread::Builder::new()
        .name("loyd".into())
        .spawn(move || {
            let mut identity = identity::Identity::new(&dir);
            loop {
                std::thread::sleep(Duration::from_secs(1));
                identity.tick(&storage, &npcs);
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
    live::start(app_data_dir.clone());
    poe2::start(app, app_data_dir);
    diag::line("loyd start: done");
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
