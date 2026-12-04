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
pub mod diag;
pub mod games;
#[cfg(test)]
mod i18n_check;
pub mod identity;
pub mod mouse;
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
    poe2::start(app, app_data_dir);
    diag::line("loyd start: done");
}
