//! 2.1.47 (Loyd live: "Verbinde Loyalität mit Höllenhund beschwören" – Loyalty cannot be socketed
//! there in 1.0, he cut it for nothing; "Aufladen" on "Herold des Donners" the same): does a support
//! fit its skill? Only the game's facts (`src/data/poe2/gemmen-passt-1-0.json`, made by
//! `src/loyd/gemmen/make-passt.cjs` from Path of Building PoE2): the skill types of every skill and
//! the rule of every support, read as PoB's `calcLib.canGrantedEffectSupportActiveSkill` does.
//! A support that does not fit is never hidden: it is marked ("passt in 1.0 nicht auf …") and not
//! offered to cut. Unsure (a name not in the data, a companion whose beast decides): no mark.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::sync::OnceLock;

use serde_json::Value;

pub const DATA: &str = include_str!("../../../../src/data/poe2/gemmen-passt-1-0.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Yes,
    No,
    /// Not in the data, or the data cannot say (a beast tamed decides).
    Unknown,
}

fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(DATA).unwrap_or_default())
}

fn strings(v: &Value) -> Vec<&str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

/// A skill's granted effects: (skill types, minion skill types, cannot be supported).
fn skill(en: &str) -> Option<Vec<(Vec<&'static str>, Vec<&'static str>, bool)>> {
    let all = &data()["fertigkeiten"];
    let v = names(en).into_iter().find_map(|n| all.get(&n))?;
    Some(v.as_array()?.iter().map(|e| (strings(&e["t"]), strings(&e["m"]), e["cannot"].as_bool().unwrap_or(false))).collect())
}

/// A support's rule: (require, exclude, ignores the minion's types).
fn support(en: &str) -> Option<(Vec<&'static str>, Vec<&'static str>, bool)> {
    let all = &data()["unterstuetzungen"];
    let v = names(en).into_iter().find_map(|n| all.get(&n))?;
    Some((strings(&v["req"]), strings(&v["ex"]), v["noMinion"].as_bool().unwrap_or(false)))
}

/// The names to look a gem up by: its own, 1.0's (gems10.rs), and the game data's (gemmen-namen.json).
fn names(en: &str) -> Vec<String> {
    let mut out = super::gems10::candidates(en);
    if let Some(n) = super::builds::game_names_of(en) {
        out.extend(n);
    }
    out
}

/// PoB's `doesTypeExpressionMatch`: a list in reverse Polish notation (OR, AND, NOT); true if any
/// value left on the stack is true.
fn matches(list: &[&str], types: &[&str], minion: &[&str]) -> bool {
    let mut st: Vec<bool> = Vec::new();
    for x in list {
        match *x {
            "OR" => {
                let b = st.pop().unwrap_or(false);
                let a = st.pop().unwrap_or(false);
                st.push(a || b);
            }
            "AND" => {
                let b = st.pop().unwrap_or(false);
                let a = st.pop().unwrap_or(false);
                st.push(a && b);
            }
            "NOT" => {
                let a = st.pop().unwrap_or(false);
                st.push(!a);
            }
            t => st.push(types.contains(&t) || minion.contains(&t)),
        }
    }
    st.into_iter().any(|b| b)
}

fn fits_effects(sup: &(Vec<&str>, Vec<&str>, bool), effects: &[(Vec<&str>, Vec<&str>, bool)]) -> bool {
    let (req, ex, no_minion) = sup;
    effects.iter().any(|(t, m, cannot)| {
        if *cannot || (!ex.is_empty() && matches(ex, t, &[])) {
            return false;
        }
        req.is_empty() || matches(req, t, if *no_minion { &[] } else { m })
    })
}

/// Does `support_en` fit `skill_en`? `with`: the other gems of its group – a meta gem (Blasphemy,
/// Mortar Cannon) passes a support on to the skills socketed in it.
pub fn fits(skill_en: &str, support_en: &str, with: &[&str]) -> Fit {
    let Some(sup) = support(support_en) else { return Fit::Unknown };
    let Some(effects) = skill(skill_en) else { return Fit::Unknown };
    // The beast a companion gem tames brings its own types; the gem alone says too little.
    if effects.iter().all(|(t, _, _)| !t.contains(&"CreatesMinion")) && effects.iter().any(|(t, _, _)| t.contains(&"Companion")) {
        return Fit::Unknown;
    }
    if fits_effects(&sup, &effects) {
        return Fit::Yes;
    }
    if effects.iter().any(|(t, _, _)| t.contains(&"Meta")) {
        for w in with {
            if let Some(e) = skill(w) {
                if fits_effects(&sup, &e) {
                    return Fit::Yes;
                }
            }
        }
        // A partner not in the data: unsure.
        if with.iter().any(|w| skill(w).is_none() && support(w).is_none()) {
            return Fit::Unknown;
        }
    }
    Fit::No
}

/// 2.1.47: what a gem asks of the attributes, in % (strength, dexterity, intelligence); None: not known.
pub fn needs(en: &str) -> Option<[u32; 3]> {
    let all = &data()["attribute"];
    let v = names(en).into_iter().find_map(|n| all.get(&n))?;
    let a = v.as_array()?;
    Some([0, 1, 2].map(|i| a.get(i).and_then(Value::as_u64).unwrap_or(0) as u32))
}

/// The mark after a support that does not fit: " ⚠️ passt in 1.0 nicht auf Höllenhund beschwören".
pub fn mark(skill_shown: &str, lang: &str) -> String {
    match lang {
        "en" => format!(" ⚠️ doesn’t fit {skill_shown} in 1.0"),
        "fr" => format!(" ⚠️ ne va pas sur {skill_shown} en 1.0"),
        _ => format!(" ⚠️ passt in 1.0 nicht auf {skill_shown}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.1.54 (A1, PoE2 1.0.0c): Spell Cascade can support Living Bomb now (loyd.gg's Comet build uses it).
    #[test]
    fn patch_1_0_0c_spell_cascade_supports_living_bomb() {
        assert_eq!(fits("Living Bomb", "Spell Cascade", &[]), Fit::Yes);
    }

    #[test]
    fn what_loyd_found_live() {
        assert_eq!(fits("Summon Infernal Hound", "Loyalty", &[]), Fit::No, "Loyalty needs a companion");
        assert_eq!(fits("Herald of Thunder", "Innervate", &[]), Fit::No, "Innervate excludes persistent skills");
        assert_eq!(fits("Skeletal Sniper", "Multishot I", &[]), Fit::Yes);
        assert_eq!(fits("Skeletal Sniper", "Fire Attunement", &[]), Fit::Yes);
        // A meta gem passes the support on to what is socketed in it.
        assert_eq!(fits("Mortar Cannon", "Multishot II", &[]), Fit::No);
        assert_eq!(fits("Mortar Cannon", "Multishot II", &["Explosive Grenade"]), Fit::Yes);
        assert_eq!(fits("Blasphemy", "Slow Potency", &["Temporal Chains"]), Fit::Yes);
        // Unsure: not in the data, or a tamed beast.
        assert_eq!(fits("Weapon basic attack", "Rapid Attacks I", &[]), Fit::Unknown);
        assert_eq!(fits("Companion", "Meat Shield II", &[]), Fit::Unknown);
    }

    #[test]
    fn the_rule_reads_reverse_polish() {
        assert!(matches(&["CreatesMinion", "Persistent", "AND"], &["CreatesMinion", "Persistent"], &[]));
        assert!(!matches(&["CreatesMinion", "Persistent", "AND"], &["CreatesMinion"], &[]));
        assert!(matches(&["Attack", "NOT"], &["Spell"], &[]));
        // Without an operator: any of them (PoB).
        assert!(matches(&["Hit", "Spell"], &["Spell"], &[]));
        assert!(matches(&["Attack"], &["Minion"], &["Attack"]), "a minion's attack counts");
        assert!(data()["fertigkeiten"].as_object().is_some_and(|m| m.len() > 500));
        assert!(data()["unterstuetzungen"].as_object().is_some_and(|m| m.len() > 500));
    }
}
