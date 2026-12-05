//! "🔴 Loyd ist live" and the launch countdown, for the PoE2 card and the
//! start page.
//!
//! Live: loyd.gg knows when Loyd streams on Twitch. The app asks only a
//! versioned endpoint (`GET https://loyd.gg/api/v1/live`, LOYDGG-WUENSCHE.md),
//! at most every 4 minutes while the app runs, no Twitch key of its own.
//! Until loyd.gg has it (404), the hint stays quietly off and the app asks
//! again in 30 minutes. Settings: "Hinweis, wenn Loyd live ist".
//!
//! Countdown: Path of Exile 2 1.0 on 11.12.2026 (GGG's date). The hour is not
//! announced yet: then only the days and "Uhrzeit folgt". Gone after the day.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::{Path, PathBuf};
use std::time::Duration;

use parking_lot::Mutex;
use serde_json::{Value, json};

pub const URL: &str = "https://loyd.gg/api/v1/live";
pub const TWITCH: &str = "https://www.twitch.tv/loyd";
/// Settings: the hint (on unless "false"); "Beispiel zeigen" (its value
/// changes with each press: a made-up "live" for a minute).
pub const KEY: &str = "loyd.live";
pub const TEST_KEY: &str = "loyd.liveTest";
const EVERY: Duration = Duration::from_secs(4 * 60);
const AGAIN: Duration = Duration::from_secs(30 * 60);
const TEST_MS: i64 = 60_000;

/// The launch day (local calendar date) and, once GGG says it, the hour as
/// unix ms (None: "Uhrzeit folgt").
pub const LAUNCH_DAY: (i32, u32, u32) = (2026, 12, 11);
pub const LAUNCH_AT: Option<i64> = None;

#[derive(Default)]
struct Now {
    live: Option<(bool, String, String)>,
    test_until: i64,
}

static NOW: Mutex<Now> = Mutex::new(Now { live: None, test_until: 0 });

/// loyd.gg's answer: `{"loyd": {"live": true, "titel": "…", "spiel": "…"}}`.
pub fn read(text: &str) -> Option<(bool, String, String)> {
    let v: Value = serde_json::from_str(text).ok()?;
    let l = v.get("loyd")?;
    let s = |k: &str| l.get(k).and_then(Value::as_str).unwrap_or("").chars().take(140).collect::<String>();
    Some((l.get("live")?.as_bool()?, s("titel"), s("spiel")))
}

fn setting(dir: &Path, key: &str) -> Option<String> {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get(key).and_then(|x| x.as_str()).map(str::to_string))
}

/// Live now (or the example): for the card and the start page; null when not
/// (or switched off).
pub fn status(dir: &Path, now: i64) -> Value {
    if setting(dir, KEY).as_deref() == Some("false") || crate::loyd::remote::off("live") {
        return Value::Null;
    }
    let n = NOW.lock();
    if now < n.test_until {
        return json!({ "live": true, "titel": "Beispiel", "spiel": "Path of Exile 2", "url": TWITCH, "test": true });
    }
    match &n.live {
        Some((true, titel, spiel)) => json!({ "live": true, "titel": titel, "spiel": spiel, "url": TWITCH }),
        _ => Value::Null,
    }
}

/// Asks loyd.gg now and then; watches the example button.
pub fn start(dir: PathBuf) {
    std::thread::Builder::new()
        .name("loyd-live".into())
        .spawn(move || {
            let mut next = std::time::Instant::now() + Duration::from_secs(20);
            let mut test_seen: Option<Option<String>> = None;
            loop {
                std::thread::sleep(Duration::from_secs(2));
                let t = setting(&dir, TEST_KEY);
                if test_seen.as_ref().is_some_and(|o| *o != t) {
                    NOW.lock().test_until = crate::clock::now_ms() + TEST_MS;
                }
                test_seen = Some(t);
                if std::time::Instant::now() < next {
                    continue;
                }
                if setting(&dir, KEY).as_deref() == Some("false") {
                    NOW.lock().live = None;
                    next = std::time::Instant::now() + EVERY;
                    continue;
                }
                match crate::loyd::poe2::route::fetch_first(&[URL], |t| read(t).is_some()) {
                    Ok(text) => {
                        NOW.lock().live = read(&text);
                        next = std::time::Instant::now() + EVERY;
                    }
                    Err(_) => {
                        // Not there yet (404) or no net: quietly off, later again.
                        NOW.lock().live = None;
                        next = std::time::Instant::now() + AGAIN;
                    }
                }
            }
        })
        .ok();
}

/// The countdown for `now` (unix ms) in the computer's time: days and hours
/// left (with the hour), or days to the day ("Uhrzeit folgt"); "today" on the
/// day; None after it.
pub fn countdown(now: i64) -> Option<Value> {
    use chrono::{Local, TimeZone};
    let today = Local.timestamp_millis_opt(now).single()?.date_naive();
    let day = chrono::NaiveDate::from_ymd_opt(LAUNCH_DAY.0, LAUNCH_DAY.1, LAUNCH_DAY.2)?;
    if let Some(at) = LAUNCH_AT {
        let left = at - now;
        if left <= -6 * 3_600_000 {
            return None;
        }
        let h = (left.max(0) / 3_600_000) as i64;
        return Some(json!({ "days": h / 24, "hours": h % 24, "timeKnown": true, "today": left <= 0 }));
    }
    let days = (day - today).num_days();
    if days < 0 {
        return None;
    }
    Some(json!({ "days": days, "timeKnown": false, "today": days == 0, "date": "11.12." }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_answer_and_countdown() {
        assert_eq!(read(r#"{"loyd":{"live":true,"titel":"Akt 1 Rennen","spiel":"Path of Exile 2"}}"#), Some((true, "Akt 1 Rennen".into(), "Path of Exile 2".into())));
        assert_eq!(read(r#"{"loyd":{"live":false}}"#).map(|l| l.0), Some(false));
        assert!(read("<html>404</html>").is_none());
        use chrono::{Local, TimeZone};
        let at = |d: u32, h: u32| Local.with_ymd_and_hms(2026, 12, d, h, 0, 0).single().unwrap().timestamp_millis();
        let c = countdown(at(5, 12)).unwrap();
        assert_eq!((c["days"].as_i64(), c["timeKnown"].as_bool(), c["today"].as_bool()), (Some(6), Some(false), Some(false)));
        assert_eq!(countdown(at(11, 9)).unwrap()["today"], true);
        assert!(countdown(at(12, 9)).is_none(), "gone after the day");
    }
}
