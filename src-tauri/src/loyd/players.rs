//! 2.1.51: „🟢 X nutzen gerade die loyd.gg-App“ – one small line on top of the „✨ Funktionen“ menu,
//! the same number and threshold as on loyd.gg (set in loyd.gg's admin; under it loyd.gg says
//! `{"n": null}` and nothing shows). Asked only while the menu is opened, at most every 5 minutes,
//! from the versioned endpoint `GET https://loyd.gg/api/v1/app-spielen` (LOYDGG-2.1.51.md). Not there
//! yet (404) or no net: nothing shows, again in 30 minutes. Never on the card, never over the game.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use parking_lot::Mutex;
use serde_json::Value;

pub const URL: &str = "https://loyd.gg/api/v1/app-spielen";
const EVERY_MS: i64 = 5 * 60_000;
const AGAIN_MS: i64 = 30 * 60_000;
/// loyd.gg's emergency switch name.
pub const OFF: &str = "spielen";

#[derive(Debug, Default)]
struct Now {
    n: Option<u64>,
    /// When to ask next (0: at once).
    next_at: i64,
    busy: bool,
}

static NOW: Mutex<Now> = Mutex::new(Now { n: None, next_at: 0, busy: false });

/// loyd.gg's answer (live since 13.12.2026: `{"n":112,"sichtbar":true}`, under the threshold
/// `{"n":null,"sichtbar":false}`): Some(Some(n)) – show n; Some(None) – nothing; None – not this format.
pub fn read(text: &str) -> Option<Option<u64>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let n = v.get("n")?;
    if v.get("sichtbar").and_then(Value::as_bool) == Some(false) || n.is_null() {
        return Some(None);
    }
    n.as_u64().filter(|n| *n > 0).map(Some)
}

/// The number to show now (None: nothing).
pub fn shown() -> Option<u64> {
    if crate::loyd::remote::off(OFF) {
        return None;
    }
    NOW.lock().n
}

/// The menu is open: ask loyd.gg when due (in the background).
pub fn ask(now: i64) {
    if crate::loyd::remote::off(OFF) || std::env::var_os("LOYD_NO_DOWNLOAD").is_some() {
        return;
    }
    {
        let mut s = NOW.lock();
        if s.busy || now < s.next_at {
            return;
        }
        s.busy = true;
    }
    std::thread::Builder::new()
        .name("loyd-players".into())
        .spawn(move || {
            let got = crate::loyd::poe2::route::fetch_first(&[URL], |t| read(t).is_some());
            let mut s = NOW.lock();
            s.busy = false;
            match got.ok().and_then(|t| read(&t)) {
                Some(n) => {
                    s.n = n;
                    s.next_at = now + EVERY_MS;
                }
                None => {
                    s.n = None;
                    s.next_at = now + AGAIN_MS;
                }
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_as_loyd_gg_says_it() {
        assert_eq!(read(r#"{"n":212}"#), Some(Some(212)));
        assert_eq!(read(r#"{"n":null}"#), Some(None), "under the threshold: nothing");
        // loyd.gg live (13.12.2026): `sichtbar` decides.
        assert_eq!(read(r#"{"n":112,"sichtbar":true}"#), Some(Some(112)));
        assert_eq!(read(r#"{"n":null,"sichtbar":false}"#), Some(None));
        assert_eq!(read(r#"{"n":112,"sichtbar":false}"#), Some(None), "sichtbar:false – nothing, whatever n says");
        assert_eq!(read("<html>404</html>"), None);
        assert_eq!(read(r#"{"x":1}"#), None);
        // Only the menu shows it – never the card or a note over the game.
        let panel = include_str!("panel.html");
        assert!(panel.contains("s.playing ? `<div class=\"players\""));
        assert!(!include_str!("poe2/page.html").contains("s.playing") && !include_str!("poe2/page.html").contains("players"));
        assert!(include_str!("poe2/server.rs").contains("crate::loyd::players::ask("));
        assert!(URL.contains("/api/v1/"), "only versioned loyd.gg endpoints from the app");
    }
}
