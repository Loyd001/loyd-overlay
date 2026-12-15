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
/// How often to ask (and once at the start). 2.1.50 (NACHTEST 9, from the 2.1.51 plan): every 10 minutes,
/// every 4 while PoE2 runs; never twice within 2 minutes (one request for all numbers).
pub const EVERY_MS: i64 = 10 * 60_000;
pub const EVERY_GAME_MS: i64 = 4 * 60_000;
pub const MIN_MS: i64 = 2 * 60_000;
/// 2.1.50: the answers already seen (× pressed), per number – shown again only when it changed.
pub const SEEN_FILE: &str = "poe2-meldungen-gesehen.json";

/// Time to ask again? `last`: the last ask (0: not yet – at once).
pub fn due(last: i64, now: i64, game: bool) -> bool {
    let gap = now - last;
    last == 0 || gap >= MIN_MS && gap >= if game { EVERY_GAME_MS } else { EVERY_MS }
}

/// What one answer is (its words and whether it is marked done): seen once, not again.
pub fn seen_key(answer: &str, fixed: bool) -> String {
    format!("{}|{answer}", if fixed { "erledigt" } else { "offen" })
}

pub fn load_seen(dir: &Path) -> std::collections::BTreeMap<String, String> {
    super::read_json(&dir.join(SEEN_FILE))
}

pub fn save_seen(dir: &Path, seen: &std::collections::BTreeMap<String, String>) {
    let _ = crate::atomic_file::write(&dir.join(SEEN_FILE), serde_json::to_string(seen).unwrap_or_default().as_bytes());
}

/// 2.1.50 (NACHTEST 9): from loyd.gg's answer, the one to show – (number, words, marked done). Every
/// answer counts, done or not; one seen already (same words, same state) does not come again, a changed
/// one does (answered first, "Erledigt" later). Ignored numbers go from `kept`.
pub fn pick(list: &[(String, Status)], kept: &mut Vec<String>, seen: &std::collections::BTreeMap<String, String>) -> Option<(String, String, bool)> {
    let mut out = None;
    for (nr, st) in list {
        if !kept.contains(nr) {
            continue;
        }
        let (answer, fixed) = match st {
            Status::Ignored => {
                kept.retain(|n| n != nr);
                continue;
            }
            Status::Open => continue,
            Status::Done(a) => (a.clone(), true),
            Status::Answered(a) => (a.clone(), false),
        };
        if out.is_none() && seen.get(nr) != Some(&seen_key(&answer, fixed)) {
            out = Some((nr.clone(), answer, fixed));
        }
    }
    out
}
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

/// 2.1.51: the report window in the app sends here (LOYDGG-2.1.51.md); not there yet: the form in the browser.
pub const SEND_URL: &str = "https://loyd.gg/api/v1/meldung";
/// The kinds the window offers.
pub const KINDS: [&str; 3] = ["fehler", "idee", "frage"];

/// 2.1.51: what the app sends – the player's words (10–1000 characters), the kind, a name or Discord name
/// and „wo genau“ when given, and what the app knows (game, version, area, level, build, look, language)
/// with a new number for the answer. Nothing else; never a character name of another player.
pub fn body(text: &str, kind: &str, name: &str, wo: &str, info: &Value, nr: &str) -> Result<Value, &'static str> {
    let clean = |s: &str, n: usize| s.chars().filter(|c| !c.is_control() || *c == '\n').collect::<String>().trim().chars().take(n).collect::<String>();
    let text = clean(text, 1000);
    if text.chars().count() < 10 {
        return Err("text");
    }
    let get = |k: &str, n: usize| info.get(k).and_then(Value::as_str).map(|s| clean(s, n)).unwrap_or_default();
    // 2.1.53: class and weapon kind with the build – loyd.gg shows the build field (`Build: …`, 60 characters);
    // own fields too, for when loyd.gg reads them.
    let (klasse, waffe) = (get("klasse", 30), get("waffe", 20));
    let extra = [klasse.as_str(), waffe.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
    let build = if extra.is_empty() { get("build", 60) } else { format!("{} ({extra})", get("build", 60)).chars().take(60).collect() };
    // 2.1.53: the look as loyd.gg knows it (einfach|profi|schlank) – „Alles“ / „Einfach“ were dropped there.
    let modus = match get("modus", 12).as_str() {
        "Einfach" => "einfach",
        "Alles" => "profi",
        "Karte" => "schlank",
        m => if ["einfach", "profi", "schlank"].contains(&m) { m } else { "" },
    }
    .to_string();
    Ok(serde_json::json!({
        "quelle": "app",
        "text": text,
        "kategorie": if KINDS.contains(&kind) { kind } else { "fehler" },
        "name": clean(name, 100),
        "wo": clean(wo, 120),
        "spiel": get("spiel", 12),
        "version": get("version", 20),
        "gebiet": get("gebiet", 80),
        "stufe": get("stufe", 3),
        "build": build,
        "klasse": klasse,
        "waffe": waffe,
        "modus": modus,
        "sprache": get("sprache", 2),
        "nr": nr,
    }))
}

/// loyd.gg's answer to a sent report: Ok(its number, if it gave one) on 2xx; Err("viele") on 429,
/// Err("text") on 400, Err("weg") for anything else (not there yet, no net) – then the browser form.
pub fn sent(status: u16, text: &str) -> Result<Option<String>, &'static str> {
    match status {
        200..=299 => Ok(serde_json::from_str::<Value>(text).ok().and_then(|v| v.get("nr").and_then(Value::as_str).map(str::to_string)).filter(|n| valid(n))),
        429 => Err("viele"),
        400 => Err("text"),
        _ => Err("weg"),
    }
}

/// POST the report to loyd.gg: (HTTP status, body). No net: Err.
#[cfg(feature = "loyd-net")]
pub fn post(body: &Value) -> Result<(u16, String), String> {
    post_to(SEND_URL, body)
}

/// The same POST to any address (tests send it to a local listener). The body is UTF-8 JSON and says so.
#[cfg(feature = "loyd-net")]
pub fn post_to(url: &str, body: &Value) -> Result<(u16, String), String> {
    tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).user_agent("loyd-overlay").build().map_err(|e| e.to_string())?;
        let resp = client.post(url).header("content-type", "application/json; charset=utf-8").body(body.to_string().into_bytes()).send().await.map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        Ok((status, resp.text().await.unwrap_or_default()))
    })
}

#[cfg(not(feature = "loyd-net"))]
pub fn post(_body: &Value) -> Result<(u16, String), String> {
    Err("built without loyd-net".into())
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

    /// 2.1.50 (NACHTEST 9, Meldung 21): every answer comes into the app – answered, then "Erledigt";
    /// × on the first does not lose the second; the same answer never twice.
    #[test]
    fn every_answer_reaches_the_app() {
        let nr = "hcmmxx1q11m0n6kgol4y0bft".to_string();
        let mut kept = vec!["aaaaaaaaaaaaaaaa".to_string(), nr.clone()];
        let mut seen = std::collections::BTreeMap::new();
        // What loyd.gg says for Meldung 21 now (13.12.2026, checked live).
        let done = parse(r#"{"meldungen":[{"nr":"hcmmxx1q11m0n6kgol4y0bft","status":"erledigt","antwort":"Test-Antwort","sprache":"de","at":"2026-12-13T17:46:11.432Z"}]}"#).unwrap();
        assert_eq!(pick(&done, &mut kept, &seen), Some((nr.clone(), "Test-Antwort".into(), true)));
        // Answered first (status still "offen"): shown; × – then "Erledigt": shown again, with "Behoben".
        let open = parse(r#"{"meldungen":[{"nr":"hcmmxx1q11m0n6kgol4y0bft","status":"offen","antwort":"Schau ich mir an"}]}"#).unwrap();
        let first = pick(&open, &mut kept, &seen).unwrap();
        assert_eq!((first.1.as_str(), first.2), ("Schau ich mir an", false));
        seen.insert(nr.clone(), seen_key(&first.1, first.2));
        assert_eq!(pick(&open, &mut kept, &seen), None, "seen: not again");
        assert!(kept.contains(&nr), "an open answer keeps the number");
        assert_eq!(pick(&done, &mut kept, &seen).map(|x| x.2), Some(true), "marked done later: shown");
        // Done with no words: still shown ("Deine Meldung wurde behoben").
        let bare = parse(r#"{"meldungen":[{"nr":"hcmmxx1q11m0n6kgol4y0bft","status":"erledigt","antwort":null}]}"#).unwrap();
        assert_eq!(pick(&bare, &mut kept, &seen), Some((nr.clone(), String::new(), true)));
        // A number not kept here, or ignored: nothing; ignored goes.
        let other = parse(r#"{"meldungen":[{"nr":"zzzzzzzzzzzzzzzz","status":"erledigt","antwort":"x"},{"nr":"aaaaaaaaaaaaaaaa","status":"ignoriert"}]}"#).unwrap();
        assert_eq!(pick(&other, &mut kept, &seen), None);
        assert_eq!(kept, vec![nr.clone()]);
    }

    /// 2.1.51: the report window – what goes out, and what loyd.gg's answer means.
    /// 2.1.51: umlauts arrive as UTF-8 – the whole way of the „Senden“ button: the window's
    /// encodeURIComponent, the local server's decode, body() and the POST (here to a local listener).
    #[cfg(feature = "loyd-net")]
    #[test]
    fn umlauts_are_sent_as_utf8() {
        use std::io::{Read, Write};
        let typed = "TEST 2.1.51 Umlaute äöüß ÄÖÜ – bitte löschen";
        // What encodeURIComponent makes of it in the window:
        let from_window: String = typed.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        let text = super::super::server::decode(&from_window);
        assert_eq!(text, typed);
        let b = body(&text, "frage", "", "", &serde_json::json!({}), "aaaaaaaaaaaaaaaa").unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let got = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut all = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap();
                all.extend_from_slice(&buf[..n]);
                let Some(end) = all.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                let head = String::from_utf8_lossy(&all[..end]).to_lowercase();
                let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:")).map_or(0, |v| v.trim().parse().unwrap());
                if all.len() >= end + 4 + len {
                    s.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 11\r\nconnection: close\r\n\r\n{\"ok\":true}").unwrap();
                    return (head, all[end + 4..end + 4 + len].to_vec());
                }
            }
        });
        assert_eq!(post_to(&format!("http://127.0.0.1:{port}/api/v1/meldung"), &b).unwrap().0, 200);
        let (head, raw) = got.join().unwrap();
        assert!(head.contains("content-type: application/json; charset=utf-8"), "{head}");
        // The raw bytes: ä ö ü ß Ä Ö Ü – in UTF-8, never one byte each (Windows-1252 would be E4 F6 FC DF … 96).
        let want = "äöüß ÄÖÜ –".as_bytes();
        assert_eq!(&want[..4], [0xC3, 0xA4, 0xC3, 0xB6]);
        assert!(raw.windows(want.len()).any(|w| w == want));
        assert_eq!(serde_json::from_slice::<Value>(&raw).unwrap()["text"], typed);
    }

    #[test]
    fn a_report_from_the_window() {
        let info = serde_json::json!({ "spiel": "poe2", "version": "2.1.51", "gebiet": "G1_2", "stufe": "12", "build": "minion-army-infernalist", "modus": "einfach", "sprache": "de", "charakter": "NieSenden" });
        assert_eq!(body("zu kurz", "fehler", "", "", &info, "aaaaaaaaaaaaaaaa"), Err("text"));
        let b = body("  Der Boss heißt im Spiel anders.\u{0007}  ", "idee", "Loyd#8619", "Akt 1", &info, "aaaaaaaaaaaaaaaa").unwrap();
        assert_eq!(b["text"], "Der Boss heißt im Spiel anders.");
        assert_eq!((b["kategorie"].as_str(), b["name"].as_str(), b["wo"].as_str(), b["quelle"].as_str()), (Some("idee"), Some("Loyd#8619"), Some("Akt 1"), Some("app")));
        assert_eq!((b["version"].as_str(), b["gebiet"].as_str(), b["modus"].as_str(), b["nr"].as_str()), (Some("2.1.51"), Some("G1_2"), Some("einfach"), Some("aaaaaaaaaaaaaaaa")));
        assert!(b.get("charakter").is_none(), "only the listed fields go out");
        assert_eq!(body(&"x".repeat(5000), "???", "", "", &info, "a").unwrap()["text"].as_str().map(|t| t.chars().count()), Some(1000));
        assert_eq!(body(&"x".repeat(20), "???", "", "", &info, "a").unwrap()["kategorie"], "fehler");
        assert_eq!(sent(200, r#"{"ok":true,"nr":"bbbbbbbbbbbbbbbb"}"#), Ok(Some("bbbbbbbbbbbbbbbb".into())));
        // loyd.gg live (13.12.2026), the one test report: 200 {ok, nr} – the number to ask for the answer.
        assert_eq!(sent(200, r#"{"ok":true,"nr":"5sz02puhv1620vw70vvelwuy"}"#), Ok(Some("5sz02puhv1620vw70vvelwuy".into())));
        assert_eq!((sent(400, r#"{"error":"text"}"#), sent(429, r#"{"error":"zu_viele"}"#), sent(403, "")), (Err("text"), Err("viele"), Err("weg")));
        // The fields loyd.gg takes (text, kategorie, name, wo, spiel, version, gebiet, stufe, build, modus, sprache, nr).
        let keys: Vec<String> = b.as_object().unwrap().keys().cloned().collect();
        for k in ["text", "kategorie", "name", "wo", "spiel", "version", "gebiet", "stufe", "build", "modus", "sprache", "nr"] {
            assert!(keys.iter().any(|x| x == k), "{k}");
        }
        // 2.1.53: class and weapon kind go along (with the build, which loyd.gg shows; and as own fields); the look
        // as loyd.gg knows it.
        let info2 = serde_json::json!({ "spiel": "poe2", "version": "2.1.53", "stufe": "26", "build": "lightning-arrow-deadeye", "klasse": "Jägerin", "waffe": "spear", "modus": "Alles", "sprache": "de" });
        let b2 = body("Ein Schild sei in der Nebenhand besser", "fehler", "", "", &info2, "a").unwrap();
        assert_eq!(b2["build"], "lightning-arrow-deadeye (Jägerin, spear)");
        assert_eq!((b2["klasse"].as_str(), b2["waffe"].as_str(), b2["modus"].as_str()), (Some("Jägerin"), Some("spear"), Some("profi")));
        assert_eq!(body(&"x".repeat(20), "fehler", "", "", &serde_json::json!({ "build": "keiner", "modus": "Einfach" }), "a").unwrap()["build"], "keiner");
        assert_eq!(body(&"x".repeat(20), "fehler", "", "", &serde_json::json!({ "modus": "Einfach" }), "a").unwrap()["modus"], "einfach");
        assert_eq!(sent(201, ""), Ok(None));
        assert_eq!((sent(429, ""), sent(400, ""), sent(404, ""), sent(500, "")), (Err("viele"), Err("text"), Err("weg"), Err("weg")));
        assert!(SEND_URL.contains("/api/v1/"));
    }

    #[test]
    fn asked_often_but_never_too_often() {
        assert!(due(0, 5, false), "at the start: at once");
        let t = 1_000_000_000;
        assert!(!due(t, t + 60_000, true), "never within 2 minutes");
        assert!(!due(t, t + 3 * 60_000, true) && due(t, t + 4 * 60_000, true), "PoE2 runs: every 4 minutes");
        assert!(!due(t, t + 9 * 60_000, false) && due(t, t + 10 * 60_000, false), "else every 10");
    }
}

