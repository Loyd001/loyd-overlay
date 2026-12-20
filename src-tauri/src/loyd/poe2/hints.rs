//! Hints from the player's own log, nothing hidden (CLAUDE.md "Hinweise"):
//!
//! - "Nichts vergessen": an act done with "Nicht verpassen" rewards (★) of
//!   that act not ticked: "⚠️ Du hast +20 maximales Leben in Akt 1 liegen
//!   lassen!", once per reward and character.
//! - Stufen-Warnung: the character 4+ levels under the area, said once (not
//!   at every area again: only after 15 minutes or when the gap grew).
//! - Händler-Suche: a text for the vendor's search box (Ctrl+F, Ctrl+V) that
//!   lights up what helps the build now (its skill levels, movement speed).
//!   The player pastes it; the app presses no key in the game.
//! - Rennen gegen Loyd: Loyd's act times (loyd.gg, live on launch day)
//!   against yours; Loyd's own app sends his (a key he enters himself).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::route::{Progress, Route};

/// Settings, each on unless "false".
pub const MISS_KEY: &str = "loyd.poe2.missWarn";
pub const LEVEL_KEY: &str = "loyd.poe2.levelWarn";
pub const RACE_KEY: &str = "loyd.poe2.loydRace";
/// Loyd's own app: the key to send his act times (never logged or shown).
pub const STREAMER_KEY: &str = "loyd.poe2.streamerKey";
/// Settings → "Streamer-Modus": the key field shows and is used only then.
pub const STREAMER_MODE_KEY: &str = "loyd.poe2.streamerMode";
pub const TIMES_URLS: [&str; 1] = ["https://loyd.gg/data/poe2/loyd-zeiten.json"];
pub const POST_URL: &str = "https://loyd.gg/api/v1/poe2/loyd-zeiten";
/// The level gap that is worth a word.
pub const LEVEL_GAP: u32 = 4;
const LEVEL_AGAIN_MS: i64 = 15 * 60_000;

fn t3<'a>(lang: &str, de: &'a str, en: &'a str, fr: &'a str) -> &'a str {
    match lang {
        "en" => en,
        "fr" => fr,
        _ => de,
    }
}

/// A reward left behind: its id, the area (id, name) and the reward's text.
#[derive(Debug, Clone, PartialEq)]
pub struct Missed {
    pub id: String,
    pub area_id: String,
    pub area: String,
    pub text: String,
}

/// The permanent rewards of `act` that `who` has not ticked and was not told
/// about yet.
pub fn missed_in_act(route: &Route, progress: &Progress, who: &str, act: u32, told: &BTreeSet<String>, lang: &str) -> Vec<Missed> {
    route
        .areas
        .iter()
        .filter(|a| a.act == act)
        .flat_map(|a| a.rewards.iter().map(move |r| (a, r)))
        .filter(|(_, r)| r.permanent && !r.id.is_empty() && !progress.done(who, &r.id) && !told.contains(&r.id))
        .map(|(a, r)| Missed {
            id: r.id.clone(),
            area_id: a.id.clone(),
            area: a.name.get(lang).unwrap_or(&a.id).to_string(),
            text: r.text.get(lang).unwrap_or("").to_string(),
        })
        .collect()
}

/// The reward in a few words: "+10 % Kälteresistenz dauerhaft (Head of the
/// Winter Wolf benutzen)" → "+10 % Kälteresistenz".
pub fn short_reward(text: &str) -> String {
    let mut s = text.split(" (").next().unwrap_or(text).trim().to_string();
    for w in [" dauerhaft", " permanently", " de façon permanente", " permanent"] {
        if let Some(x) = s.strip_suffix(w) {
            s = x.trim().to_string();
        }
    }
    s
}

pub fn missed_note(m: &Missed, act: u32, lang: &str) -> String {
    let r = short_reward(&m.text);
    match lang {
        // 2.1.51c (Meldung 2: „Lebendiger Ritus … deine App sagt mir, ich hätte es nicht erledigt“): the log never
        // shows what was picked up or used – asked, never said as a fact.
        "en" => format!("❓ Got {r} in Act {act}? Then tick it."),
        "fr" => format!("❓ {r} récupéré dans l’acte {act} ? Alors coche-le."),
        _ => format!("❓ {r} in Akt {act} geholt? Dann abhaken."),
    }
}

/// The level warning's state: when it was said, at which gap.
#[derive(Debug, Clone, Default)]
pub struct LevelWarn {
    pub at: i64,
    pub gap: u32,
}

impl LevelWarn {
    /// The note to show now, if any: the gap is LEVEL_GAP or more, and it was
    /// not said in the last 15 minutes (unless the gap grew by 2).
    pub fn check(&mut self, level: u32, area_level: u32, town: bool, now: i64, lang: &str) -> Option<String> {
        if town || level == 0 || area_level <= level {
            return None;
        }
        let gap = area_level - level;
        if gap < LEVEL_GAP {
            return None;
        }
        if self.at > 0 && now - self.at < LEVEL_AGAIN_MS && gap < self.gap + 2 {
            return None;
        }
        self.at = now;
        self.gap = gap;
        Some(match lang {
            "en" => format!("You're {gap} levels below the area – a little farming pays off."),
            "fr" => format!("Tu as {gap} niveaux de moins que la zone – farmer un peu vaut le coup."),
            _ => format!("Du bist {gap} Stufen unter dem Gebiet – kurz farmen lohnt sich."),
        })
    }
}

// ------------------------------------------------------------ vendor search

/// What a build looks for at the vendor, by its skills: "spell", "minion",
/// "projectile", "melee", "attack". Unknown builds: by class.
pub fn vendor_tags(extra: &Value, slug: &str, cls: &str) -> Vec<String> {
    if let Some(t) = extra.get("haendler").and_then(|h| h.get(slug)).and_then(Value::as_array) {
        return t.iter().filter_map(Value::as_str).map(str::to_string).collect();
    }
    let t = match cls {
        "witch" | "sorceress" | "druid" => "spell",
        "warrior" | "monk" | "duelist" | "shadow" => "melee",
        _ => "projectile",
    };
    vec![t.to_string()]
}

/// The search box's longest text the app makes. 2.1.51c (TEST-51b: Loyd pasted 82 and 162 characters at
/// Shambrin in the German game – both stood whole in the box and matched): 160.
pub const VENDOR_MAX: usize = 160;

/// The vendor search text in the game's language: movement speed, the build's skill levels, life and the
/// resistances, as a regex in quotes ("a|b"), at most VENDOR_MAX (quotes included). 2.1.51c: the pieces
/// Loyd checked in the game (TEST-51b), single resistances instead of „widerst“.
pub fn vendor_search(tags: &[String], lang: &str) -> String {
    let frag = |k: &str| -> &str {
        match (k, lang) {
            ("move", "de") => "erhöhte bewegungsg",
            ("move", "fr") => "vitesse de déplacement",
            ("move", _) => "increased movement s",
            ("life", "de") => "maximalem leb",
            ("life", "fr") => "de vie maximale",
            ("life", _) => "to maximum life",
            ("fire", "de") => "zu feuerw",
            ("fire", "fr") => "la résistance au feu",
            ("fire", _) => "to fire res",
            ("cold", "de") => "zu kältew",
            ("cold", "fr") => "la résistance au froid",
            ("cold", _) => "to cold res",
            ("lightning", "de") => "zu blitzw",
            ("lightning", "fr") => "la résistance à la foudre",
            ("lightning", _) => "to lightning res",
            ("chaos", "de") => "zu chaosw",
            ("chaos", "fr") => "la résistance au chaos",
            ("chaos", _) => "to chaos res",
            ("allres", "de") => "allen elem",
            ("allres", "fr") => "toutes les résistances",
            ("allres", _) => "to all elemental",
            ("spell", "de") => "aller zauber",
            ("spell", "fr") => "s de sort",
            ("spell", _) => "all spell",
            ("minion", "de") => "aller kreaturen",
            ("minion", "fr") => "s de créatures",
            ("minion", _) => "all minion",
            ("projectile", "de") => "aller projektil",
            ("projectile", "fr") => "s à projectiles",
            ("projectile", _) => "all projectile",
            ("melee", "de") => "aller nahkampf",
            ("melee", "fr") => "s de mêlée",
            ("melee", _) => "all melee",
            ("attack", "de") => "aller angriff",
            ("attack", "fr") => "s d'attaque",
            ("attack", _) => "all attack",
            _ => "",
        }
    };
    let keys = std::iter::once("move").chain(tags.iter().map(String::as_str)).chain(["life", "fire", "cold", "lightning", "chaos", "allres"]);
    fit_search(keys.map(frag).filter(|f| !f.is_empty()).map(str::to_string).collect(), &[])
}

/// One search group in quotes ("a|b|c") of at most VENDOR_MAX characters: `keep` (a weapon type) always,
/// of `parts` as many as fit, in their order; no piece twice.
pub fn fit_search(parts: Vec<String>, keep: &[String]) -> String {
    let len = |l: &[String]| l.iter().map(|p| p.chars().count() + 1).sum::<usize>() + 1;
    let mut out: Vec<String> = Vec::new();
    for p in parts {
        if p.is_empty() || out.contains(&p) || keep.contains(&p) {
            continue;
        }
        let mut next = out.clone();
        next.push(p);
        if len(&[next.as_slice(), keep].concat()) > VENDOR_MAX {
            break;
        }
        out = next;
    }
    out.extend(keep.iter().cloned());
    format!("\"{}\"", out.join("|"))
}

/// 2.1.51c: loyd.gg's ready search text of a build (builds.json `suchtext`, format in loyd.gg's
/// LOYDGG-ANTWORT-FORMAT.md: `{ ausruestung: { de, en, fr }, waffe?: { de, en, fr } }`, each one group in
/// quotes, in the game's language) – the same as the page says, cut to VENDOR_MAX (its weapon type kept).
/// None when it is missing or not one plain group: then the app's own text.
pub fn site_search(suchtext: &Value, lang: &str) -> Option<String> {
    let group = |k: &str| -> Option<Vec<String>> {
        let t = suchtext.get(k)?.get(lang)?.as_str()?.trim();
        let inner = t.strip_prefix('"')?.strip_suffix('"')?;
        if inner.is_empty() || inner.contains('"') {
            return None;
        }
        Some(inner.split('|').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect())
    };
    let gear = group("ausruestung")?;
    let weapon = group("waffe").unwrap_or_default();
    Some(fit_search(gear, &weapon))
}

// ---------------------------------------------------------- race vs. Loyd

/// Loyd's act times from loyd-zeiten.json: act → (act ms, total ms).
pub fn loyd_times(v: &Value) -> BTreeMap<u32, (i64, i64)> {
    if v.get("format").and_then(Value::as_str) != Some("loyd-poe2-zeiten") {
        return BTreeMap::new();
    }
    v.get("akte")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| Some((a.get("akt")?.as_u64()? as u32, (a.get("ms")?.as_i64()?, a.get("gesamtMs").and_then(Value::as_i64).unwrap_or(0)))))
        .collect()
}

/// 2.1.48: when Loyd's app last sent an act time (loyd-zeiten.json "stand", ms), 0 unknown.
pub fn loyd_stand(v: &Value) -> i64 {
    v.get("stand").and_then(Value::as_str).and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp_millis()).unwrap_or(0)
}

/// 2.1.48: how fresh Loyd's last act time must be for "Rennen läuft!".
pub const RACE_FRESH_MS: i64 = 3 * 3600 * 1000;

/// 2.1.48 (Loyd: "Rennen läuft" only in a real race, else "Zuschauen"): Loyd is live and his app
/// sent an act time within the last 3 hours (loyd.gg names no race of its own).
pub fn race_live(live: bool, stand: i64, now: i64) -> bool {
    live && stand > 0 && now - stand >= -60_000 && now - stand <= RACE_FRESH_MS
}

/// "🔥 3 Min schneller als Loyd" / "2 Min langsamer als Loyd" for an act
/// time against Loyd's (None under a minute apart: "gleichauf").
pub fn race_words(mine: i64, loyd: i64, lang: &str) -> String {
    let d = mine - loyd;
    let m = (d.abs() + 30_000) / 60_000;
    if m == 0 {
        return t3(lang, "gleichauf mit Loyd", "neck and neck with Loyd", "à égalité avec Loyd").to_string();
    }
    if d < 0 {
        format!("🔥 {m} {}", t3(lang, "Min schneller als Loyd", "min faster than Loyd", "min plus rapide que Loyd"))
    } else {
        format!("{m} {}", t3(lang, "Min langsamer als Loyd", "min slower than Loyd", "min plus lent que Loyd"))
    }
}

/// What Loyd's app sends at the end of an act (POST_URL, key in the header).
pub fn race_post(act: u32, ms: i64, total: i64, league: &str, class: &str, at: i64) -> Value {
    json!({
        "format": "loyd-poe2-zeit", "version": 1, "akt": act, "ms": ms, "gesamtMs": total,
        "liga": league, "klasse": class,
        "zeit": chrono::DateTime::from_timestamp_millis(at).map(|t| t.to_rfc3339()).unwrap_or_default(),
    })
}

/// A race milestone (2.1.31; same address and key as the act times):
/// "stufe90", "ersteKarte", "ersterBoss", with the run's time so far.
pub fn milestone_post(what: &str, total: i64, level: u32, league: &str, class: &str, at: i64) -> Value {
    json!({
        "format": "loyd-poe2-zeit", "version": 1, "meilenstein": what, "gesamtMs": total, "stufe": level,
        "liga": league, "klasse": class,
        "zeit": chrono::DateTime::from_timestamp_millis(at).map(|t| t.to_rfc3339()).unwrap_or_default(),
    })
}

/// Send one act time (Loyd's app only). The key goes in the header and
/// nowhere else; errors are logged without it.
#[cfg(feature = "loyd-net")]
pub fn send_time(body: &Value, key: &str, ua: &str) -> Result<u16, String> {
    // Umbau, Teil C: nothing is sent while the Vorführ-Modus runs.
    if super::demo::blocks() {
        return Err("Vorführ-Modus".into());
    }
    tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(10)).user_agent(ua).build().map_err(|e| e.to_string())?;
        let resp = client
            .post(POST_URL)
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {}", key.trim()))
            .body(body.to_string())
            .send()
            .await
            .map_err(|e| e.without_url().to_string())?;
        Ok(resp.status().as_u16())
    })
}

#[cfg(not(feature = "loyd-net"))]
pub fn send_time(_body: &Value, _key: &str, _ua: &str) -> Result<u16, String> {
    Err("built without loyd-net".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestone_has_the_race_format() {
        let m = milestone_post("ersteKarte", 3_600_000, 65, "Standard", "Hexe", 0);
        assert_eq!((m["format"].as_str(), m["meilenstein"].as_str(), m["stufe"].as_u64()), (Some("loyd-poe2-zeit"), Some("ersteKarte"), Some(65)));
        assert!(m.get("akt").is_none());
    }

    #[test]
    fn rewards_left_in_an_act_once() {
        let f = serde_json::from_str(super::super::route::BUILT_IN_FIELDS).unwrap();
        let route = Route::from_json(super::super::route::BUILT_IN_ROUTE, &f).unwrap();
        let mut p = Progress::default();
        let all = missed_in_act(&route, &p, "Me", 1, &BTreeSet::new(), "de");
        assert!(!all.is_empty(), "act 1 has rewards not to miss");
        p.set("Me", &all[0].id, true);
        let told: BTreeSet<String> = all.iter().skip(1).take(1).map(|m| m.id.clone()).collect();
        let left = missed_in_act(&route, &p, "Me", 1, &told, "de");
        assert_eq!(left.len(), all.len() - 1 - told.len(), "ticked and told ones are not told again");
        assert!(missed_note(&all[0], 1, "de").starts_with("❓ ") && missed_note(&all[0], 1, "de").ends_with("in Akt 1 geholt? Dann abhaken."));
        assert_eq!(short_reward("+10 % Kälteresistenz dauerhaft (Head of the Winter Wolf benutzen)"), "+10 % Kälteresistenz");
    }

    #[test]
    fn the_level_warning_is_said_once() {
        let mut w = LevelWarn::default();
        assert!(w.check(10, 13, false, 0, "de").is_none(), "3 under: fine");
        assert!(w.check(10, 14, false, 1_000, "de").unwrap().contains("4 Stufen unter"));
        assert!(w.check(10, 14, false, 60_000, "de").is_none(), "next area: not again");
        assert!(w.check(10, 15, false, 120_000, "de").is_none(), "one more: not again");
        assert!(w.check(10, 16, false, 180_000, "de").is_some(), "grew by 2: again");
        assert!(w.check(10, 16, false, 200_000, "de").is_none());
        assert!(w.check(10, 16, false, 200_000 + LEVEL_AGAIN_MS, "de").is_some(), "15 minutes later");
        assert!(w.check(10, 20, true, 10_000_000, "de").is_none(), "never in town");
    }

    #[test]
    fn the_vendor_search_fits_the_box() {
        let s = vendor_search(&["spell".into()], "de");
        assert_eq!(s, "\"erhöhte bewegungsg|aller zauber|maximalem leb|zu feuerw|zu kältew|zu blitzw|zu chaosw|allen elem\"", "2.1.51c: life and every resistance");
        // TEST-51b: Loyd's 162 characters stood whole in the German box: 160 is safe.
        assert_eq!("\"erhöhte bewegungsg|maximales leb|zu feuerw|zu kältew|zu blitzw|aller nahk|speere|zu chaosw|maximales man|energiesch|zu geschick|zu intell|zu stärke|aller zauber\"".chars().count(), 162);
        let v: Value = serde_json::from_str(include_str!("../../../../src/data/poe2/trade-stats.json")).unwrap();
        for lang in ["de", "en", "fr"] {
            let s = vendor_search(&["minion".into(), "spell".into(), "projectile".into(), "melee".into()], lang);
            assert!(s.chars().count() <= VENDOR_MAX, "{lang}: {s}");
            // Every piece is in a text of the game (its own words in this language).
            let texts: Vec<String> = v[lang].as_array().unwrap().iter().filter_map(|r| r[2].as_str()).map(str::to_lowercase).collect();
            for piece in s.trim_matches('"').split('|') {
                assert!(texts.iter().any(|t| t.contains(piece)), "{lang}: „{piece}“ is in no text of the game");
            }
        }
        assert_eq!(vendor_tags(&json!({}), "x", "witch"), vec!["spell".to_string()]);
    }

    /// 2.1.51c: loyd.gg's text per build (the page's), cut to 160 with the weapon type kept.
    #[test]
    fn the_sites_search_text_is_used_and_fits() {
        let st = json!({ "ausruestung": { "de": "\"erhöhte bewegungsg|aller nahk|maximalem leb|zu feuerw|zu kältew|zu blitzw|allen elem|erhöhte angriffsg|zu chaosw|zu stärke|zu geschick|maximalem man|energiesch|zu intell\"" }, "waffe": { "de": "\"speere\"" } });
        let s = site_search(&st, "de").unwrap();
        assert!(s.chars().count() <= VENDOR_MAX, "{s}");
        assert!(s.starts_with("\"erhöhte bewegungsg|aller nahk|maximalem leb") && s.ends_with("|speere\""), "{s}");
        assert!(site_search(&st, "en").is_none(), "no text in this language: the app's own");
        assert!(site_search(&json!({ "ausruestung": { "de": "\"a\" \"!b\"" } }), "de").is_none(), "two groups: the app's own");
        // The real file from loyd.gg (as downloaded with the builds): every build's text fits.
        let b: Value = serde_json::from_str(include_str!("../../../../src/data/poe2/builds.json")).unwrap();
        for x in b["builds"].as_array().into_iter().flatten() {
            if let Some(t) = x.get("suchtext") {
                for lang in ["de", "en", "fr"] {
                    if let Some(s) = site_search(t, lang) {
                        assert!(s.chars().count() <= VENDOR_MAX, "{lang}: {s}");
                    }
                }
            }
        }
    }

    #[test]
    fn against_loyd() {
        let v = json!({ "format": "loyd-poe2-zeiten", "version": 1, "akte": [{ "akt": 1, "ms": 2_480_000, "gesamtMs": 2_480_000 }] });
        assert_eq!(loyd_times(&v).get(&1), Some(&(2_480_000, 2_480_000)));
        assert!(loyd_times(&json!({ "akte": [] })).is_empty());
        // 2.1.48: "Rennen läuft" only live and with an act time of the last 3 hours.
        let stand = loyd_stand(&json!({ "format": "loyd-poe2-zeiten", "stand": "2026-12-12T20:13:00+01:00" }));
        assert_eq!(stand, chrono::DateTime::parse_from_rfc3339("2026-12-12T19:13:00Z").unwrap().timestamp_millis());
        assert!(race_live(true, stand, stand + 3_600_000));
        assert!(!race_live(false, stand, stand + 3_600_000), "not live: Zuschauen is not shown either");
        assert!(!race_live(true, stand, stand + RACE_FRESH_MS + 1), "an old race: Zuschauen");
        assert!(!race_live(true, 0, stand), "no times: Zuschauen");
        assert_eq!(loyd_stand(&json!({})), 0);
        assert_eq!(race_words(2_285_000, 2_480_000, "de"), "🔥 3 Min schneller als Loyd");
        assert_eq!(race_words(2_600_000, 2_480_000, "de"), "2 Min langsamer als Loyd");
        let p = race_post(1, 2_285_000, 2_285_000, "Forbidden Rites", "Hexe", 0);
        assert_eq!(p["akt"], 1);
        assert!(p.get("key").is_none() && !p.to_string().contains("Bearer"), "no key in the body");
    }
}
