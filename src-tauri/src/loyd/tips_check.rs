//! Tests only (2.1.32): every button, input and named figure of the card,
//! the item window and our dark windows has a Mini-Info (`tips.js`), in
//! German, English and French; every setting of ours too (`loyd.tips.…`).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeSet;

const TIPS_JS: &str = include_str!("tips.js");
const PAGES: [(&str, &str); 3] = [
    ("page.html", include_str!("poe2/page.html")),
    ("item.html", include_str!("poe2/item.html")),
    ("panel.html", include_str!("panel.html")),
];

/// The texts in tips.js (between /*TIPS*/ and /*END*/, plain JSON).
fn tips() -> serde_json::Value {
    let a = TIPS_JS.find("/*TIPS*/").expect("/*TIPS*/") + 8;
    let b = TIPS_JS.find("/*END*/").expect("/*END*/");
    serde_json::from_str(&TIPS_JS[a..b]).expect("tips.js: the texts as JSON")
}

/// Every `data-tip="key"` and `dataset.tip = "key"`/`btn(…, "key"` written out.
fn used(src: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for marker in ["data-tip=\"", "dataset.tip = \""] {
        let mut rest = src;
        while let Some(p) = rest.find(marker) {
            rest = &rest[p + marker.len()..];
            let key: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if !key.is_empty() && rest[key.len()..].starts_with('"') {
                out.insert(key);
            }
        }
    }
    // item.html's btn(class, text, "key", …).
    let mut rest = src;
    while let Some(p) = rest.find("btn(") {
        rest = &rest[p + 4..];
        let call: String = rest.chars().take(160).collect();
        if let Some(k) = call.split(", \"").nth(2).or_else(|| call.split(", \"").nth(1)) {
            let key: String = k.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if !key.is_empty() && k[key.len()..].starts_with('"') && key.starts_with("it") {
                out.insert(key);
            }
        }
    }
    out
}

#[test]
fn every_control_has_a_mini_info_in_three_languages() {
    let t = tips();
    let keys = |l: &str| t[l].as_object().unwrap_or_else(|| panic!("tips.js: {l}")).keys().cloned().collect::<BTreeSet<_>>();
    let (de, en, fr) = (keys("de"), keys("en"), keys("fr"));
    assert!(de.len() > 80, "many Mini-Infos");
    assert_eq!(de, en, "tips.js: de and en differ");
    assert_eq!(de, fr, "tips.js: de and fr differ");
    for l in ["de", "en", "fr"] {
        for (k, v) in t[l].as_object().unwrap() {
            let v = v.as_str().unwrap_or("");
            assert!(!v.is_empty() && v.chars().count() <= 80, "{l}.{k}: short ({v})");
        }
    }
    for (name, src) in PAGES {
        assert!(src.contains("/poe2/tips.js"), "{name} loads tips.js");
        // Every button and input tag (HTML and the pages' own templates) has one.
        for tag in ["<button", "<input"] {
            let mut rest = src;
            while let Some(p) = rest.find(tag) {
                rest = &rest[p..];
                let end = rest.find('>').unwrap_or(rest.len());
                let el = &rest[..end];
                assert!(el.contains("data-tip"), "{name}: no Mini-Info on {el}");
                rest = &rest[tag.len()..];
            }
        }
        // Buttons made in code: only through the helper that takes one.
        for made in ["createElement(\"button\")", "el(\"button\", \"\""] {
            assert!(!src.contains(made), "{name}: a button made without a Mini-Info ({made})");
        }
        for key in used(src) {
            assert!(de.contains(&key), "{name} uses the Mini-Info {key}, missing in tips.js");
        }
    }
    // The figures of the card named in the round (Gebietsstufe, Tode, Fortschritt …).
    let page = PAGES[0].1;
    for (id, key) in [("areaMeta", "areaLevel"), ("deaths", "deaths"), ("level", "level"), ("count", "count"), ("emap", "map"), ("etoday", "today"), ("keybar", "keys"), ("who", "who"), ("splits", "splits")] {
        let at = page.find(&format!("id=\"{id}\"")).unwrap_or_else(|| panic!("#{id}"));
        let tagend = page[at..].find('>').unwrap() + at;
        assert!(page[at..tagend].contains(&format!("data-tip=\"{key}\"")), "#{id}: Mini-Info {key}");
    }
    assert!(page.contains("data-tip=\"buildBar\""), "the build's progress bar");
}

/// Our settings: each control's text key has its Mini-Info `loyd.tips.<part>.<name>`.
#[test]
fn every_setting_of_ours_has_a_mini_info() {
    let langs: Vec<serde_json::Value> = [include_str!("../../../src/data/i18n/loyd/de.json"), include_str!("../../../src/data/i18n/loyd/en.json"), include_str!("../../../src/data/i18n/loyd/fr.json")]
        .iter()
        .map(|j| serde_json::from_str(j).unwrap())
        .collect();
    // Texts that are no control (a status, a hint, a choice inside a list).
    const NOT: [&str; 34] = [
        "meterPauseS",
        "discordAlways", "discordPlaying", "discordOff",
        "dataChecking", "dataNone", "dataStand", "dataTitle", "filterGentle", "filterNormal", "filterStrict", "leaguePh", "logFile", "logNone", "resetDone", "streamerKeyHint", "tip",
        "clear", "none", "press", "single", "takenPoe", "takenSteam", "ee2",
        "alreadyReady", "busy", "checking", "found", "installing", "latest", "noAnswer", "offline", "waiting", "store",
    ];
    let src = [include_str!("../../../public/src/js/loydGames.js"), include_str!("../../../public/src/js/loydPoe2Keys.js")].concat();
    let mut seen = 0;
    for sec in ["games", "update", "sound", "poe2Keys"] {
        let marker = format!("\"loyd.{sec}.");
        let mut rest = src.as_str();
        while let Some(p) = rest.find(&marker) {
            rest = &rest[p + marker.len()..];
            let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if name.is_empty() || !rest[name.len()..].starts_with('"') || NOT.contains(&name.as_str()) {
                continue;
            }
            seen += 1;
            for (l, j) in ["de", "en", "fr"].iter().zip(&langs) {
                let tip = j["loyd"]["tips"][sec][&name].as_str().unwrap_or("");
                assert!(!tip.is_empty(), "loyd.tips.{sec}.{name} missing in {l}.json");
            }
        }
    }
    assert!(seen > 30, "our settings found: {seen}");
}

/// 2.1.34 (TEST-23/24): A2Tools hides `.settingsHint` unless a section shows
/// them; "Über" (the PoE2 log line, the credits) and our game settings must.
#[test]
fn hints_in_about_and_our_settings_are_visible() {
    let upstream = include_str!("../../../src/styles.css");
    assert!(upstream.contains(".settingsHint {\n  display: none;") || upstream.contains(".settingsHint {\r\n  display: none;"), "A2Tools still hides them by default");
    let theme = include_str!("../../../src/loyd/theme.css");
    // 2.1.50: the keys' notes too ("Nutzt du auch Exiled Exchange 2? …").
    let theme = theme.replace("\r\n", "\n");
    assert!(theme.contains("#settingsSection-about .settingsHint,\n.loydGames .settingsHint,\n.loydPoe2Keybinds .settingsHint { display: block;"));
    // The line itself is made there, from the module's own answer.
    let js = include_str!("../../../public/src/js/loydGames.js");
    assert!(js.contains("invoke(\"loyd_poe2_log\")") && js.contains("logLine.className = \"settingsHint\""));
}

/// 2.1.34: the key bar is a wrapping flex row in the overlay (obs-hide made it a
/// block, and "F6 Passivbaum" ran off the card).
#[test]
fn the_key_bar_wraps_by_group() {
    let page = include_str!("poe2/page.html");
    assert!(page.contains("body.overlay .keybar.obs-hide { display: flex; }"));
    assert!(page.contains(".keybar > span { white-space: nowrap; flex: none; }"));
}
