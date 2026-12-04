//! loyd.gg Overlay's own additions to the A2Tools meter. They run beside the
//! A2Tools code and use only its public interfaces (`DataStorage`,
//! `NpcLookup`, `character_sheets`), so the parser stays as upstream has it.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

pub mod identity;

use std::sync::Arc;
use std::time::Duration;

use crate::combat::data_storage::DataStorage;
use crate::i18n::lookup::NpcLookup;

/// Started once the storage exists (app.rs). One thread, once a second.
pub fn start(storage: Arc<DataStorage>, npcs: Arc<NpcLookup>) {
    std::thread::Builder::new()
        .name("loyd".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_secs(1));
            identity::name_yourself(&storage, &crate::character_sheets::all());
            identity::name_missed_dummies(&storage, &npcs);
        })
        .ok();
}
