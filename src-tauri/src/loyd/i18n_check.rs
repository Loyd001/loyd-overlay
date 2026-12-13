//! Tests only: every text of ours in German, English and French (TEST-5: an
//! English button in a German app). Checks
//! - the overlay's texts (`src/data/i18n/loyd/{de,en,fr}.json`): the same
//!   keys in all three;
//! - every `loyd.…` text key the Settings scripts and index.html use: there
//!   in all three (settings keys, which are not texts, are listed apart);
//! - the PoE2 card's and the start page's own texts (`T = { de, en, fr }`):
//!   the same keys in all three.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeSet;

const DE: &str = include_str!("../../../src/data/i18n/loyd/de.json");
const EN: &str = include_str!("../../../src/data/i18n/loyd/en.json");
const FR: &str = include_str!("../../../src/data/i18n/loyd/fr.json");

const SOURCES: [(&str, &str); 6] = [
    ("loydNpcap.js", include_str!("../../../public/src/js/loydNpcap.js")),
    ("loydGames.js", include_str!("../../../public/src/js/loydGames.js")),
    ("loydPoe2Keys.js", include_str!("../../../public/src/js/loydPoe2Keys.js")),
    ("loydMeter.js", include_str!("../../../public/src/js/loydMeter.js")),
    ("loydLinks.js", include_str!("../../../public/src/js/loydLinks.js")),
    ("index.html", include_str!("../../../index.html")),
];

/// `loyd.…` strings that are settings or stored values, not texts.
const SETTINGS_KEYS: [&str; 28] = [
    "loyd.heartbeat",
    "loyd.storeBuild",
    "loyd.poe2.",
    "loyd.sound",
    "loyd.discord",
    "loyd.live",
    "loyd.liveTest",
    "loyd.liveAsleyia",
    "loyd.liveAsleyiaTest",
    "loyd.updateTest",
    "loyd.soundVolume",
    "loyd.poe2.build",
    "loyd.openFeatures",
    "loyd.poe2.tips",
    "loyd.introAgain",
    "loyd.updateInstallNow",
    "loyd.poe2.itemCheck",
    "loyd.attempts",
    "loyd.poe2.callouts",
    "loyd.poe2.openAreas",
    "loyd.poe2.bestTimes",
    "loyd.autoUpdate",
    "loyd.updateStatus",
    "loyd.updateCheckNow",
    "loyd.resetPositions",
    "loyd.closeExplained",
    "loyd.poe2.key.",
    "loyd.games.",
];

fn leaves(v: &serde_json::Value, prefix: &str, out: &mut BTreeSet<String>) {
    match v {
        serde_json::Value::Object(m) => {
            for (k, x) in m {
                let p = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                leaves(x, &p, out);
            }
        }
        _ => {
            out.insert(prefix.to_string());
        }
    }
}

fn keys(json: &str) -> BTreeSet<String> {
    let v: serde_json::Value = serde_json::from_str(json).expect("i18n JSON");
    let mut out = BTreeSet::new();
    leaves(&v, "", &mut out);
    out
}

/// The `loyd.…` string literals of a source (not template ones).
fn used_keys(src: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for quote in ['"', '\''] {
        let open = format!("{quote}loyd.");
        let mut rest = src;
        while let Some(i) = rest.find(&open) {
            let tail = &rest[i + 1..];
            let end = tail.find(quote).unwrap_or(tail.len());
            let key = &tail[..end];
            if !key.contains("${") && !key.contains(' ') && key.len() > 5 {
                out.insert(key.to_string());
            }
            rest = &tail[end.min(tail.len())..];
        }
    }
    out
}

fn is_setting(key: &str) -> bool {
    SETTINGS_KEYS.iter().any(|s| key == *s || (s.ends_with('.') && key.starts_with(s) && !key.starts_with("loyd.games.") ))
        || (key.starts_with("loyd.games.") && key.ends_with(".hidden"))
}

/// The keys of one language's block in a page's `T = { de: { … }, en: … }`.
fn page_keys(page: &str, lang: &str) -> BTreeSet<String> {
    let start = page.find(&format!("\n  {lang}: {{")).unwrap_or_else(|| panic!("no {lang} block"));
    let body = &page[start + 6..];
    let end = ["\n  de: {", "\n  en: {", "\n  fr: {", "\n};"].iter().filter_map(|m| body.find(m)).min().unwrap_or(body.len());
    let block = &body[..end];
    // key: "…"  — a name right before `: "`.
    let mut out = BTreeSet::new();
    let bytes = block.as_bytes();
    let mut i = 0;
    while let Some(p) = block[i..].find(": \"") {
        let at = i + p;
        let mut s = at;
        while s > 0 && (bytes[s - 1].is_ascii_alphanumeric() || bytes[s - 1] == b'_') {
            s -= 1;
        }
        let before = block[..s].trim_end();
        if s < at && (before.ends_with('{') || before.ends_with(',')) {
            out.insert(block[s..at].to_string());
        }
        i = at + 3;
    }
    out
}

#[test]
fn every_text_in_three_languages() {
    // Our texts (loyd.…) in all three; the others are overrides of A2Tools'
    // texts in one language (its own text serves the rest).
    let ours = |j: &str| keys(j).into_iter().filter(|k| k.starts_with("loyd.")).collect::<BTreeSet<_>>();
    let (de, en, fr) = (ours(DE), ours(EN), ours(FR));
    let missing = |a: &BTreeSet<String>, b: &BTreeSet<String>| a.difference(b).cloned().collect::<Vec<_>>();
    assert!(missing(&de, &en).is_empty(), "German, not English: {:?}", missing(&de, &en));
    assert!(missing(&de, &fr).is_empty(), "German, not French: {:?}", missing(&de, &fr));
    assert!(missing(&en, &de).is_empty(), "English, not German: {:?}", missing(&en, &de));
    for (file, src) in SOURCES {
        for key in used_keys(src) {
            if is_setting(&key) {
                continue;
            }
            for (lang, set) in [("de", &de), ("en", &en), ("fr", &fr)] {
                assert!(set.contains(&key), "{file} uses {key}, missing in {lang}.json");
            }
        }
    }
}

#[test]
fn the_pages_say_everything_in_three_languages() {
    for (name, page) in [("PoE2 card", include_str!("poe2/page.html")), ("start page", include_str!("start.html")), ("item check", include_str!("poe2/item.html")), ("panel", include_str!("panel.html"))] {
        let de = page_keys(page, "de");
        assert!(de.len() > 3, "{name}: German texts found");
        for lang in ["en", "fr"] {
            let other = page_keys(page, lang);
            let gone: Vec<_> = de.symmetric_difference(&other).collect();
            assert!(gone.is_empty(), "{name}: de and {lang} differ in {gone:?}");
        }
    }
}

#[test]
fn the_checker_sees_a_missing_text() {
    let src = r#"t("loyd.update.checkNow", "x"); t("loyd.nowhere.atAll", "y"); set("loyd.autoUpdate");"#;
    let used = used_keys(src);
    assert!(used.contains("loyd.update.checkNow") && used.contains("loyd.nowhere.atAll"));
    assert!(is_setting("loyd.autoUpdate") && is_setting("loyd.games.poe2.hidden") && !is_setting("loyd.games.title"));
    assert!(!keys(DE).contains("loyd.nowhere.atAll"));
    let page = "const T = {\n  de: { a: \"1\", b: \"2 : x\" },\n  en: { a: \"1\" },\n};";
    assert_eq!(page_keys(page, "de").len(), 2);
    assert_eq!(page_keys(page, "en").len(), 1);
}
