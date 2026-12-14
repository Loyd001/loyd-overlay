//! 2.1.51b „Kontext statt Menü“ (TEST-51: a beginner never finds what is behind ✨ Funktionen): what
//! helps right now comes by itself as ONE small line on the card – never in a fight, never two at once,
//! × closes it for this visit, „Nicht mehr zeigen“ for good (per kind).
//!
//! - In town or the hideout: set up the gear (while nothing is kept), the vendor search text, a reward
//!   not ticked yet (asked, the log never shows it), a new gem for the build.
//! - 2.1.51c (TEST-51b): × closes that kind until the next area – the next kind comes, none returns in the
//!   same visit (only the last one closed was kept: reward and gem took turns without end).
//! - Entering the area before a boss (a moment only): the boss tips.
//! - „Einfach“: only the gear and the vendor search text.
//!
//! The passive point and the ascendancy stay where they are (the build box says them already).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use serde_json::{Value, json};

/// Settings: a kind never again („Nicht mehr zeigen“), e.g. `loyd.poe2.ctxOff.vendor` = "true".
pub const OFF_PREFIX: &str = "loyd.poe2.ctxOff.";

/// The kinds, in the order they win. 2.1.51c (TEST-51b): the vendor text right after the gear – a
/// beginner never finds such a search text alone.
pub const KINDS: [&str; 5] = ["gear", "vendor", "reward", "gem", "boss"];

/// The boss line only this long after entering the area before the boss (then the fight starts).
pub const BOSS_MS: i64 = 45_000;

/// What the card knows now.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// In a town or hideout.
    pub calm: bool,
    /// „Einfach“.
    pub lean: bool,
    /// Nothing kept for this character, no setup running, its offer not shown.
    pub gear_empty: bool,
    /// The first reward left behind: (its words, its area) and the tally („6 von 8 Passivpunkten“).
    pub reward: Option<Value>,
    /// A gem of the build to take now (its level reached).
    pub gem: Option<String>,
    /// The vendor search text (the build's, or the beginner's).
    pub vendor: Option<String>,
    /// The next area's boss, while just entered.
    pub boss: Option<String>,
    /// Kinds never again.
    pub off: Vec<String>,
    /// The kinds closed with × in this visit.
    pub closed: Vec<String>,
}

/// The one line for now, or None.
pub fn pick(f: &Facts) -> Option<Value> {
    let free = |k: &str| !f.off.iter().any(|o| o == k) && !f.closed.iter().any(|c| c == k);
    let lean_ok = |k: &str| !f.lean || k == "gear" || k == "vendor";
    for k in KINDS {
        if !free(k) || !lean_ok(k) {
            continue;
        }
        let line = match k {
            "gear" if f.calm && f.gear_empty => Some(json!({ "kind": "gear" })),
            "reward" if f.calm => f.reward.as_ref().map(|r| json!({ "kind": "reward", "reward": r })),
            "gem" if f.calm => f.gem.as_ref().map(|g| json!({ "kind": "gem", "gem": g })),
            "vendor" if f.calm => f.vendor.as_ref().filter(|v| v.len() > 2).map(|v| json!({ "kind": "vendor", "text": v })),
            "boss" if !f.calm => f.boss.as_ref().map(|b| json!({ "kind": "boss", "boss": b })),
            _ => None,
        };
        if line.is_some() {
            return line;
        }
    }
    None
}

/// 2.1.51b: the beginner's vendor search without a build – movement speed, life, resistances (the game's
/// own words in its language, a regex in quotes; at most `hints::VENDOR_MAX`).
pub fn beginner_search(lang: &str) -> String {
    // 2.1.51c: up to 160 characters – movement, life and each resistance (hints.rs, checked in the game).
    super::hints::vendor_search(&[], lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town() -> Facts {
        Facts { calm: true, vendor: Some("\"bewegungsgesch|aller zauber\"".into()), ..Facts::default() }
    }

    #[test]
    fn one_line_at_a_time_and_never_in_a_fight() {
        // Town, gear empty: the gear first; then the vendor text, a reward, a gem.
        let mut f = town();
        f.gear_empty = true;
        f.reward = Some(json!({ "text": "Buch der Spezialisierung", "area": "Ogham-Felder" }));
        f.gem = Some("Feuerball".into());
        assert_eq!(pick(&f).unwrap()["kind"], "gear");
        f.gear_empty = false;
        assert_eq!(pick(&f).unwrap()["kind"], "vendor");
        assert_eq!(pick(&f).unwrap()["text"], "\"bewegungsgesch|aller zauber\"");
        // × closes it for this visit: the next one, and none comes back (TEST-51b: reward, gem, reward …).
        f.closed.push("vendor".into());
        assert_eq!(pick(&f).unwrap()["kind"], "reward");
        f.closed.push("reward".into());
        assert_eq!(pick(&f).unwrap()["kind"], "gem");
        f.closed.push("gem".into());
        assert!(pick(&f).is_none(), "all closed: nothing until the next area");
        // „Nicht mehr zeigen“ for good.
        f.closed.clear();
        f.off = vec!["vendor".into(), "reward".into()];
        assert_eq!(pick(&f).unwrap()["kind"], "gem");
        // A fight area: none of these – only the boss, just after entering the area before it.
        f.calm = false;
        assert!(pick(&f).is_none());
        f.boss = Some("Geonor".into());
        assert_eq!(pick(&f).unwrap()["kind"], "boss");
        // „Einfach“: only the gear and the vendor text.
        let mut l = town();
        l.lean = true;
        l.reward = f.reward.clone();
        l.gem = Some("Feuerball".into());
        assert_eq!(pick(&l).unwrap()["kind"], "vendor");
        l.calm = false;
        l.boss = Some("Geonor".into());
        assert!(pick(&l).is_none());
    }

    #[test]
    fn the_beginners_vendor_search_is_short_and_the_games_words() {
        let v: Value = serde_json::from_str(include_str!("../../../../src/data/poe2/trade-stats.json")).unwrap();
        for lang in ["de", "en", "fr"] {
            let s = beginner_search(lang);
            assert!(s.chars().count() <= super::super::hints::VENDOR_MAX, "{lang}: {s}");
            let texts: Vec<String> = v[lang].as_array().unwrap().iter().filter_map(|r| r[2].as_str()).map(|t| t.to_lowercase()).collect();
            for piece in s.trim_matches('"').split('|') {
                assert!(texts.iter().any(|t| t.contains(piece)), "{lang}: „{piece}“ is in no text of the game");
            }
        }
        assert_eq!(beginner_search("de"), "\"erhöhte bewegungsg|maximalem leb|zu feuerw|zu kältew|zu blitzw|zu chaosw|allen elem\"");
    }
}
