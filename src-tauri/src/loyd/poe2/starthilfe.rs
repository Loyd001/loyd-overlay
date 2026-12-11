//! 2.1.43 (PoE2 1.0, launch day): short notes for new players at the right moment, each one
//! switchable in the settings, each once per character (and per act or trial where it says so):
//!
//! - Aufstiegs-Prüfung: when the trial is near (its act, a few levels before) – the trials as the app
//!   knows them (builds-extra.json `pruefungen`, from 0.5 guides: marked "Vorschau").
//! - Stiefel: in each new act from act 2 – look for boots with movement speed.
//! - Liga: in act 1 – the Conquerors of Wraeclast league: join Varric (GGG's 1.0.0 patch notes:
//!   "join Varric and his mercenaries", supply caches brought to Varric).
//! - Gold: in act 1 – pick up gold, resetting passive points costs gold.
//!
//! Only official facts and the game itself; what is not sure yet says "Vorschau".
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeSet;
use std::path::Path;

use super::builds::Trial;

/// Settings, each on unless "false" (Einstellungen → Spiele).
pub const TRIAL_KEY: &str = "loyd.poe2.hintTrial";
pub const BOOTS_KEY: &str = "loyd.poe2.hintBoots";
pub const LEAGUE_KEY: &str = "loyd.poe2.hintLeague";
pub const GOLD_KEY: &str = "loyd.poe2.hintGold";
pub const KEYS: [&str; 4] = [TRIAL_KEY, BOOTS_KEY, LEAGUE_KEY, GOLD_KEY];

/// What was said, per character ("Lyra:trial:1"), kept in the app's folder.
pub const FILE: &str = "poe2-starthilfe.json";

/// How many levels before a trial's level its note comes.
pub const TRIAL_EARLY: u32 = 2;

pub fn load(dir: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(dir.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(dir: &Path, told: &BTreeSet<String>) {
    if let Ok(t) = serde_json::to_string(told) {
        let _ = crate::atomic_file::write(&dir.join(FILE), t.as_bytes());
    }
}

fn t3(lang: &str, de: &str, en: &str, fr: &str) -> String {
    match lang {
        "en" => en,
        "fr" => fr,
        _ => de,
    }
    .to_string()
}

fn tr(m: &std::collections::BTreeMap<String, String>, lang: &str) -> String {
    m.get(lang).or_else(|| m.get("de")).cloned().unwrap_or_default()
}

/// The notes due now for `who` (act, level), not yet told and switched on (`on(key)`); each
/// with its id (to remember it), at most one per kind.
pub fn due(who: &str, act: u32, level: u32, trials: &[Trial], told: &BTreeSet<String>, on: &dyn Fn(&str) -> bool, lang: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if who.is_empty() || act == 0 || level == 0 {
        return out;
    }
    let mut add = |key: &str, id: String, text: String| {
        if on(key) && !told.contains(&id) {
            out.push((id, text));
        }
    };
    if act == 1 && level >= 2 {
        add(LEAGUE_KEY, format!("{who}:league"), t3(lang,
            "🏰 Liga „Conquerors of Wraeclast“: Schließ dich Varric und seinen Söldnern an – in jedem Gebiet Vorräte holen und zu Varric bringen.",
            "🏰 League “Conquerors of Wraeclast”: join Varric and his mercenaries – grab the supply caches in each area and bring them to Varric.",
            "🏰 Ligue « Conquerors of Wraeclast » : rejoins Varric et ses mercenaires – récupère les réserves de chaque zone et rapporte-les à Varric."));
    }
    if act == 1 && level >= 4 {
        add(GOLD_KEY, format!("{who}:gold"), t3(lang,
            "💰 Gold immer aufheben: Passivpunkte zurücksetzen kostet Gold.",
            "💰 Always pick up gold: resetting passive points costs gold.",
            "💰 Ramasse toujours l’or : réinitialiser des points passifs coûte de l’or."));
    }
    if act >= 2 && act <= 6 {
        add(BOOTS_KEY, format!("{who}:boots:{act}"), t3(lang,
            "👢 Neuer Akt: Stiefel mit Bewegungstempo im Blick behalten – beim Händler und beim Plündern.",
            "👢 New act: keep an eye out for boots with movement speed – at vendors and in loot.",
            "👢 Nouvel acte : garde un œil sur des bottes avec vitesse de déplacement – chez les marchands et dans le butin."));
    }
    // The next trial: its act reached (a campaign trial) or a few levels before its level.
    if let Some(t) = trials.iter().filter(|t| !told.contains(&format!("{who}:trial:{}", t.nr))).min_by_key(|t| t.nr) {
        let near = if t.act > 0 { act >= t.act && level + TRIAL_EARLY >= t.level } else { level + TRIAL_EARLY >= t.level };
        if near {
            add(TRIAL_KEY, format!("{who}:trial:{}", t.nr), t3(lang,
                &format!("🔱 Bald Aufstiegs-Prüfung: {} – {}. Jede Prüfung bringt 2 Aufstiegspunkte. (Vorschau, Stand vor 1.0)", tr(&t.name, "de"), tr(&t.place, "de")),
                &format!("🔱 Ascendancy trial soon: {} – {}. Each trial gives 2 Ascendancy points. (Preview, as before 1.0)", tr(&t.name, "en"), tr(&t.place, "en")),
                &format!("🔱 Épreuve d’Ascendance bientôt : {} – {}. Chaque épreuve donne 2 points d’Ascendance. (Aperçu, état avant la 1.0)", tr(&t.name, "fr"), tr(&t.place, "fr"))));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trials() -> Vec<Trial> {
        let v: serde_json::Value = serde_json::from_str(super::super::builds::EXTRA).unwrap();
        serde_json::from_value(v["pruefungen"].clone()).unwrap()
    }

    /// Each note at its moment, once per character, each switchable, in three languages.
    #[test]
    fn beginner_notes_at_their_moment() {
        let all = |_: &str| true;
        let mut told = BTreeSet::new();
        let first = due("Lyra", 1, 2, &trials(), &told, &all, "de");
        assert_eq!(first.len(), 1);
        assert!(first[0].1.contains("Varric") && first[0].1.contains("Conquerors of Wraeclast"));
        told.insert(first[0].0.clone());
        let gold = due("Lyra", 1, 5, &trials(), &told, &all, "en");
        assert!(gold.iter().any(|(_, t)| t.contains("resetting passive points costs gold")));
        for (id, _) in gold {
            told.insert(id);
        }
        assert!(due("Lyra", 1, 8, &trials(), &told, &all, "de").is_empty(), "once each");
        // Act 2: the boots; near level 22 the first trial (Sekhemas), marked as preview.
        let a2 = due("Lyra", 2, 16, &trials(), &told, &all, "de");
        assert!(a2.iter().any(|(id, t)| id == "Lyra:boots:2" && t.contains("Bewegungstempo")));
        assert!(!a2.iter().any(|(id, _)| id.contains("trial")), "not yet at level 16");
        for (id, _) in a2 {
            told.insert(id);
        }
        let near = due("Lyra", 2, 20, &trials(), &told, &all, "fr");
        assert!(near.iter().any(|(id, t)| id == "Lyra:trial:1" && t.contains("2 points d’Ascendance") && t.contains("Aperçu")), "{near:?}");
        // Another character: all again; switched off: none of that kind.
        assert_eq!(due("Zweit", 1, 2, &trials(), &told, &all, "de").len(), 1);
        let no_league = |k: &str| k != LEAGUE_KEY;
        assert!(due("Zweit", 1, 2, &trials(), &told, &no_league, "de").is_empty());
        // Unknown where or who: nothing.
        assert!(due("", 1, 2, &trials(), &told, &all, "de").is_empty() && due("Lyra", 0, 30, &trials(), &BTreeSet::new(), &all, "de").is_empty());
        // The settings list has each switch (Einstellungen → Spiele).
        let games = include_str!("../../../../public/src/js/loydGames.js");
        assert!(KEYS.iter().all(|k| games.contains(k)), "every note can be switched off");
    }
}
