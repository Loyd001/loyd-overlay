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
/// 2.1.43: every 2 minutes ("JETZT live" soon after he starts).
const EVERY: Duration = Duration::from_secs(2 * 60);
const AGAIN: Duration = Duration::from_secs(30 * 60);
const TEST_MS: i64 = 60_000;

/// The launch day (local calendar date) and, once GGG says it, the hour as
/// unix ms (None: "Uhrzeit folgt"). 2.1.40: GGG's full release, Fri 11.12.2026
/// 19:00 UTC = 20:00 German time (patch notes 1.0.0, pathofexile2.com/community/post/683).
pub const LAUNCH_DAY: (i32, u32, u32) = (2026, 12, 11);
pub const LAUNCH_AT: Option<i64> = Some(1_797_015_600_000);
/// 2.1.40: Loyd's launch stream on Twitch, Fri 11.12.2026 16:00 German time (15:00 UTC).
pub const STREAM_AT: i64 = 1_797_001_200_000;
/// 2.1.40: the Twitch Drops for 1.0 – from the launch to the end of 26.12.2026 (German time).
pub const DROPS_END: i64 = 1_798_326_000_000;
/// 2.1.40: "Ist mein Build tot?" on loyd.gg (opened in the browser).
pub const CHECK_URL: &str = "https://loyd.gg/check";

/// The Drops' time (by the clock; loyd.gg can switch it, remote.rs `drops_on`).
pub fn drops_time(now: i64) -> bool {
    LAUNCH_AT.is_some_and(|at| now >= at) && now < DROPS_END
}

/// "Loyd live ab 16 Uhr auf Twitch" until the stream begins: its hour in the computer's time,
/// whether it is today, the weekday (0 = Monday); None while he is live (then "JETZT live").
/// 2.1.43: the next stream as loyd.gg says it (`naechster.at`), else ours; after a stream that
/// was seen live and ended: gone (or the next one loyd.gg names); a late start: shown 2 h on.
pub fn stream_line(now: i64) -> Option<Value> {
    let n = NOW.lock();
    stream_line_of(now, n.next, n.live.as_ref().is_some_and(|l| l.0), n.seen_live)
}

pub fn stream_line_of(now: i64, next: Option<i64>, live: bool, seen_live: bool) -> Option<Value> {
    use chrono::{Datelike, Local, TimeZone};
    const LATE: i64 = 2 * 3_600_000;
    let at = next.filter(|a| *a > now - LATE).unwrap_or(STREAM_AT);
    if live || now >= at + LATE || (seen_live && now >= at) {
        return None;
    }
    let t = Local.timestamp_millis_opt(at).single()?;
    let today = Local.timestamp_millis_opt(now).single()?.date_naive() == t.date_naive();
    Some(json!({ "clock": t.format("%H:%M").to_string(), "today": today, "weekday": t.weekday().num_days_from_monday() }))
}

/// 2.1.43: loyd.gg's next stream (`{"naechster": {"at": "2026-12-11T15:00:00.000Z"}}`), unix ms.
pub fn read_next(text: &str) -> Option<i64> {
    let v: Value = serde_json::from_str(text).ok()?;
    chrono::DateTime::parse_from_rfc3339(v.get("naechster")?.get("at")?.as_str()?).ok().map(|d| d.timestamp_millis())
}

#[derive(Default)]
struct Now {
    live: Option<(bool, String, String)>,
    test_until: i64,
    /// 2.1.43: loyd.gg's next stream; whether he was live since the app started.
    next: Option<i64>,
    seen_live: bool,
}

static NOW: Mutex<Now> = Mutex::new(Now { live: None, test_until: 0, next: None, seen_live: false });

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
                        let mut n = NOW.lock();
                        n.live = read(&text);
                        n.next = read_next(&text);
                        n.seen_live |= n.live.as_ref().is_some_and(|l| l.0);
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
        let h = left.max(0) / 3_600_000;
        // 2.1.40: the hour in the computer's time ("20:00" in Germany); today = the launch's date.
        let start = Local.timestamp_millis_opt(at).single()?;
        return Some(json!({ "days": h / 24, "hours": h % 24, "timeKnown": true, "today": today == start.date_naive() || left <= 0, "started": left <= 0, "clock": start.format("%H:%M").to_string() }));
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
        // 2.1.40: the hour is known – 19:00 UTC (20:00 in Germany, the computer's time).
        let c = countdown(at(5, 12)).unwrap();
        assert_eq!((c["timeKnown"].as_bool(), c["today"].as_bool(), c["started"].as_bool()), (Some(true), Some(false), Some(false)));
        let start = Local.timestamp_millis_opt(LAUNCH_AT.unwrap()).single().unwrap();
        assert_eq!(c["clock"].as_str(), Some(start.format("%H:%M").to_string().as_str()));
        assert_eq!(chrono::Utc.timestamp_millis_opt(LAUNCH_AT.unwrap()).single().unwrap().to_rfc3339(), "2026-12-11T19:00:00+00:00");
        let morning = countdown(start.timestamp_millis() - 5 * 3_600_000).unwrap();
        assert_eq!((morning["today"].as_bool(), morning["started"].as_bool(), morning["hours"].as_i64()), (Some(true), Some(false), Some(5)));
        assert_eq!(countdown(start.timestamp_millis() + 60_000).unwrap()["started"], true);
        assert!(countdown(start.timestamp_millis() + 7 * 3_600_000).is_none(), "gone a few hours after the start");
        // 2.1.40: Loyd's stream at 16:00 German time (15:00 UTC), the Drops until 26.12.
        assert_eq!(chrono::Utc.timestamp_millis_opt(STREAM_AT).single().unwrap().to_rfc3339(), "2026-12-11T15:00:00+00:00");
        assert_eq!(chrono::Utc.timestamp_millis_opt(DROPS_END).single().unwrap().to_rfc3339(), "2026-12-26T23:00:00+00:00");
        let line = stream_line(STREAM_AT - 3_600_000).unwrap();
        assert_eq!(line["clock"].as_str(), Some(Local.timestamp_millis_opt(STREAM_AT).single().unwrap().format("%H:%M").to_string().as_str()));
        // 2.1.43: loyd.gg's next stream; live: none (the page says "JETZT live"); a late start: 2 h on;
        // seen live and ended: gone; the next one loyd.gg names: shown again.
        let api = r#"{"loyd":{"live":false,"titel":"","spiel":""},"naechster":{"at":"2026-12-11T15:00:00.000Z","spiel":"poe2"}}"#;
        assert_eq!(read_next(api), Some(STREAM_AT));
        assert!(stream_line_of(STREAM_AT - 60_000, Some(STREAM_AT), false, false).is_some());
        assert!(stream_line_of(STREAM_AT + 60_000, Some(STREAM_AT), true, true).is_none(), "live: the page shows JETZT live");
        assert!(stream_line_of(STREAM_AT + 30 * 60_000, Some(STREAM_AT), false, false).is_some(), "a late start");
        assert!(stream_line_of(STREAM_AT + 3 * 3_600_000, Some(STREAM_AT), false, false).is_none());
        assert!(stream_line_of(STREAM_AT + 3_600_000, Some(STREAM_AT), false, true).is_none(), "was live, ended");
        let tomorrow = STREAM_AT + 24 * 3_600_000;
        let l = stream_line_of(STREAM_AT + 5 * 3_600_000, Some(tomorrow), false, true).unwrap();
        assert_eq!((l["today"].as_bool(), l["weekday"].as_u64()), (Some(false), Some(5)), "the next stream: Saturday");
        assert!(stream_line_of(STREAM_AT - 60_000, None, false, false).is_some(), "without loyd.gg: ours");
        // The start page: one line, "JETZT live" red and pulsing while he is, the click as before.
        let page = include_str!("start.html");
        assert!(page.contains("sb.classList.toggle(\"now\", on)") && page.contains("@keyframes livePulse") && page.contains("liveNow: \"🔴 Loyd ist JETZT live – schau rein! ↗\""));
        assert!(page.contains("document.getElementById(\"stream\").addEventListener(\"click\", () => fetch(`/start/live?t=${TOKEN}`"));
        assert!(!drops_time(LAUNCH_AT.unwrap() - 1) && drops_time(LAUNCH_AT.unwrap()) && !drops_time(DROPS_END));
    }
}
