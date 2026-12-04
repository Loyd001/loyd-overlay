//! Npcap missing (AION 2's meter reads the game's network traffic with it;
//! PoE2 needs none). Npcap's free licence allows neither bundling it nor a
//! silent install (only Npcap OEM), so the player installs it once from
//! npcap.com. Here: the meter is told every few seconds that it is missing
//! (`npcap-missing`, loydNpcap.js shows the help in the meter, so only
//! someone who opens the AION view sees it), and as soon as Npcap loads the
//! capture starts, without a restart (`npcap-installed`).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::time::Duration;

use tauri::Emitter;

use crate::capture::pcap_capturer::PcapCapturer;

/// How often the missing Npcap is looked for again.
pub const EVERY: Duration = Duration::from_secs(3);

/// Npcap loads.
pub fn available() -> bool {
    crate::platform::pcap::library_available()
}

pub fn wait_for(app: tauri::AppHandle, capturer: PcapCapturer) {
    crate::loyd::diag::line("npcap: missing, waiting for it (AION meter shows the help)");
    std::thread::Builder::new()
        .name("loyd-npcap".into())
        .spawn(move || loop {
            std::thread::sleep(EVERY);
            if available() {
                crate::loyd::diag::line("npcap: found, capture starts");
                capturer.start();
                let _ = app.emit("npcap-installed", ());
                return;
            }
            let _ = app.emit("npcap-missing", ());
        })
        .ok();
}
