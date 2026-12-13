//! "Deine Meldung wurde behoben" (2.1.35): each 🐞 report gets its own random
//! number (`&nr=` on loyd.gg's form), kept here (10 at most, the oldest goes).
//! Now and then the app asks loyd.gg how they stand
//! (`GET /api/v1/meldung?nr=a,b,…`): "erledigt" shows once on the card with
//! loyd.gg's answer, "ignoriert" goes quietly; a network error: again later.
//! Only these numbers go out – no name, nothing else. loyd.gg can switch it
//! off ("aus": "meldung").
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::Path;

use serde_json::Value;

pub const FILE: &str = "poe2-meldungen.json";
pub const URL: &str = "https://loyd.gg/api/v1/meldung";
pub const MAX: usize = 10;
/// How often to ask (and once at the start).
pub const EVERY_MS: i64 = 30 * 60_000;
/// loyd.gg's emergency switch name.
pub const OFF: &str = "meldung";

/// A new number: 24 characters a–z, 0–9, from the system's randomness.
pub fn new_nr() -> String {
    use std::hash::{BuildHasher, Hasher};
    const ABC: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut out = String::with_capacity(24);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let mut round = 0u64;
    while out.len() < 24 {
        // A fresh RandomState each round: keys from the operating system.
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(t);
        h.write_u64(round);
        let mut x = h.finish();
        for _ in 0..8 {
            if out.len() == 24 {
                break;
            }
            out.push(ABC[(x % 36) as usize] as char);
            x /= 36;
        }
        round += 1;
    }
    out
}

/// A number as loyd.gg takes it: 16–32 characters a–z, 0–9.
pub fn valid(nr: &str) -> bool {
    (16..=32).contains(&nr.len()) && nr.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

pub fn load(dir: &Path) -> Vec<String> {
    let v: Vec<String> = super::read_json(&dir.join(FILE));
    v.into_iter().filter(|n| valid(n)).collect()
}

pub fn save(dir: &Path, nrs: &[String]) {
    let _ = crate::atomic_file::write(&dir.join(FILE), serde_json::to_string(nrs).unwrap_or_default().as_bytes());
}

/// A number added; the oldest goes past `MAX`.
pub fn add(nrs: &mut Vec<String>, nr: String) {
    nrs.retain(|n| *n != nr);
    nrs.push(nr);
    let over = nrs.len().saturating_sub(MAX);
    nrs.drain(..over);
}

/// The address to ask with (all numbers kept).
pub fn query_url(nrs: &[String]) -> Option<String> {
    (!nrs.is_empty()).then(|| format!("{URL}?nr={}", nrs.join(",")))
}

/// What loyd.gg says about one number.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Open,
    Done(String),
    /// 2.1.50: answered in the admin but not marked done ("offen" with an answer).
    Answered(String),
    Ignored,
}

/// The answer, per number (unknown numbers are not in it).
pub fn parse(text: &str) -> Option<Vec<(String, Status)>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let list = v.get("meldungen")?.as_array()?;
    Some(
        list.iter()
            .filter_map(|m| {
                let nr = m.get("nr")?.as_str()?.to_string();
                let st = match m.get("status")?.as_str()? {
                    "erledigt" => Status::Done(m.get("antwort").and_then(Value::as_str).unwrap_or("").chars().take(300).collect()),
                    "ignoriert" => Status::Ignored,
                    _ => match m.get("antwort").and_then(Value::as_str).map(str::trim).filter(|a| !a.is_empty()) {
                        Some(a) => Status::Answered(a.chars().take(300).collect()),
                        None => Status::Open,
                    },
                };
                Some((nr, st))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_kept_asked_and_answered() {
        let a = new_nr();
        assert!(valid(&a) && a.len() == 24, "{a}");
        assert_ne!(a, new_nr(), "each report its own number");
        assert!(!valid("kurz") && !valid("MIT-GROSS-und-strich-123456") && !valid(&"a".repeat(33)));
        let mut nrs = Vec::new();
        for i in 0..12 {
            add(&mut nrs, format!("{i:0>16}"));
        }
        assert_eq!(nrs.len(), MAX);
        assert_eq!(nrs[0], format!("{:0>16}", 2), "the oldest went");
        assert_eq!(query_url(&nrs[..2]).unwrap(), format!("{URL}?nr=0000000000000002,0000000000000003"));
        assert!(query_url(&[]).is_none(), "nothing kept: nothing asked");
        let r = parse(r#"{"meldungen":[{"nr":"aaaaaaaaaaaaaaaa","status":"erledigt","antwort":"Behoben in 2.1.35","sprache":"de","at":"2026-12-06"},{"nr":"bbbbbbbbbbbbbbbb","status":"ignoriert"},{"nr":"cccccccccccccccc","status":"offen"}]}"#).unwrap();
        assert_eq!(r[0].1, Status::Done("Behoben in 2.1.35".into()));
        assert_eq!((r[1].1.clone(), r[2].1.clone()), (Status::Ignored, Status::Open));
        // 2.1.50: answered in the admin, not marked done – shown as an answer.
        let a = parse(r#"{"meldungen":[{"nr":"dddddddddddddddd","status":"offen","antwort":"Test zurück"},{"nr":"eeeeeeeeeeeeeeee","status":"offen","antwort":"  "}]}"#).unwrap();
        assert_eq!((a[0].1.clone(), a[1].1.clone()), (Status::Answered("Test zurück".into()), Status::Open));
        // loyd.gg's answer for a number it does not know (checked live, 05.12.2026).
        assert_eq!(parse(r#"{"meldungen":[]}"#), Some(vec![]));
        assert_eq!(parse("<html>"), None, "not JSON: try again later");
    }
}
