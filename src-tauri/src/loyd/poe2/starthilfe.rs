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

/// 2.1.43 (loyd.gg's research, "vorläufig"): where and when each trial is – Akt 2 ab Gebietsstufe 22
/// (Schlüssel von Balbala), Akt 3 Prüfung des Chaos, Endgame ab Stufe 60 und 75; else the trial's own words.
fn trial_words(t: &Trial) -> (String, String, String) {
    match t.nr {
        1 => ("Akt 2 ab Gebietsstufe 22 – Prüfung der Sekhemas (Schlüssel von Balbala)".into(), "act 2 from area level 22 – Trial of the Sekhemas (Balbala's Barya)".into(), "acte 2 dès le niveau de zone 22 – Épreuve des Sekhemas (le Barya de Balbala)".into()),
        2 => ("Akt 3 – Prüfung des Chaos".into(), "act 3 – Trial of Chaos".into(), "acte 3 – Épreuve du Chaos".into()),
        3 => ("Endgame ab Stufe 60 – Prüfung der Sekhemas".into(), "endgame from level 60 – Trial of the Sekhemas".into(), "fin de jeu dès le niveau 60 – Épreuve des Sekhemas".into()),
        4 => ("Endgame ab Stufe 75 – Prüfung der Sekhemas".into(), "endgame from level 75 – Trial of the Sekhemas".into(), "fin de jeu dès le niveau 75 – Épreuve des Sekhemas".into()),
        _ => (format!("{} – {}", tr(&t.name, "de"), tr(&t.place, "de")), format!("{} – {}", tr(&t.name, "en"), tr(&t.place, "en")), format!("{} – {}", tr(&t.name, "fr"), tr(&t.place, "fr"))),
    }
}

/// The notes due now for `who` (act, level, the area's level), not yet told and switched on (`on(key)`); each
/// with its id (to remember it), at most one per kind.
pub fn due(who: &str, act: u32, level: u32, area_level: u32, trials: &[Trial], told: &BTreeSet<String>, on: &dyn Fn(&str) -> bool, lang: &str) -> Vec<(String, String)> {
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
    // The next trial: its act reached and a few levels before its level (the character's or the
    // area's, 2.1.43: Akt 2 "ab Gebietsstufe 22"); an endgame trial by the level alone.
    if let Some(t) = trials.iter().filter(|t| !told.contains(&format!("{who}:trial:{}", t.nr))).min_by_key(|t| t.nr) {
        let lv = level.max(area_level);
        let near = if t.act > 0 { act >= t.act && lv + TRIAL_EARLY >= t.level } else { lv + TRIAL_EARLY >= t.level };
        if near {
            let (de, en, fr) = trial_words(t);
            add(TRIAL_KEY, format!("{who}:trial:{}", t.nr), t3(lang,
                &format!("🔱 Bald Aufstiegs-Prüfung: {de}. Jede Prüfung bringt 2 Aufstiegspunkte. (vorläufig)"),
                &format!("🔱 Ascendancy trial soon: {en}. Each trial gives 2 Ascendancy points. (provisional)"),
                &format!("🔱 Épreuve d’Ascendance bientôt : {fr}. Chaque épreuve donne 2 points d’Ascendance. (provisoire)")));
        }
    }
    out
}

/// 2.1.43 (TEST-43: the game's servers were off until the launch): the four notes shown without
/// the game. Only the test version (its own folder, `is_test_dir`) started with this argument
/// (`Vorfuehrung-starten.cmd` next to the test EXE). A made-up log of a new character is played
/// into a scratch run – never the player's own: no times, characters or notes kept.
pub const DEMO_ARG: &str = "--vorfuehrung";
/// The name in the made-up log.
pub const DEMO_WHO: &str = "Vorführung";

/// The made-up log: seconds after the start, the line (as Client.txt writes it, German client).
pub fn demo_script() -> Vec<(u64, String)> {
    let l = |m: &str| format!("2026/12/11 20:00:00 1 a [INFO Client 1] {m}");
    vec![
        (0, l("Generating level 1 area \"G1_1\" with seed 1")),
        (0, l(&format!(": {DEMO_WHO} (Hexe) hat Stufe 2 erreicht."))),
        (14, l(&format!(": {DEMO_WHO} (Hexe) hat Stufe 4 erreicht."))),
        (28, l("Generating level 16 area \"G2_1\" with seed 2")),
        (28, l(&format!(": {DEMO_WHO} (Hexe) hat Stufe 16 erreicht."))),
        (42, l(&format!(": {DEMO_WHO} (Hexe) hat Stufe 20 erreicht."))),
    ]
}

/// What the start window shows during the show (its own lines, newest last).
pub static DEMO_LINES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn demo_lines() -> Vec<String> {
    DEMO_LINES.lock().map(|l| l.clone()).unwrap_or_default()
}

/// Plays the made-up log: after each step the notes due then (the same `due` as in the game,
/// settings respected), to `show` (the card's notes) and the start window's lines.
pub fn play_demo(patterns: &super::parser::Patterns, trials: &[Trial], on: &dyn Fn(&str) -> bool, lang: &str, wait: &dyn Fn(u64), show: &mut dyn FnMut(&str)) {
    let mut run = super::run::Run::default();
    let mut told = BTreeSet::new();
    let say = |t: &str, show: &mut dyn FnMut(&str)| {
        if let Ok(mut l) = DEMO_LINES.lock() {
            l.push(t.to_string());
        }
        show(t);
    };
    say(&t3(lang, "▶ Vorführung: neuer Charakter, Akt 1 (simuliert, ohne Spiel)", "▶ Demo: new character, act 1 (simulated, no game)", "▶ Démo : nouveau personnage, acte 1 (simulé, sans jeu)"), show);
    let mut at = 0;
    for (sec, line) in demo_script() {
        if sec > at {
            wait(sec - at);
            at = sec;
        }
        let Some(e) = super::parser::parse_line(patterns, &line) else { continue };
        run.apply(patterns, &e, crate::clock::now_ms(), true);
        for (id, text) in due(DEMO_WHO, run.act, run.level, run.area_level, trials, &told, on, lang) {
            told.insert(id);
            say(&text, show);
        }
    }
    wait(12);
    say(&t3(lang, "■ Vorführung zu Ende", "■ Demo finished", "■ Démo terminée"), show);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.1.43: the show plays all four notes in order, without waiting here, and keeps nothing.
    #[test]
    fn the_demo_shows_all_four_notes() {
        let pats = super::super::parser::Patterns::default_set();
        let mut seen = Vec::new();
        play_demo(&pats, &trials(), &|_| true, "de", &|_| {}, &mut |t| seen.push(t.to_string()));
        let joined = seen.join("\n");
        for want in ["Varric", "Gold immer aufheben", "Bewegungstempo", "Aufstiegs-Prüfung: Akt 2 ab Gebietsstufe 22", "(vorläufig)"] {
            assert!(joined.contains(want), "{want} in {joined}");
        }
        assert!(seen.first().unwrap().starts_with("▶ Vorführung") && seen.last().unwrap().starts_with("■"));
        // One switched off: not shown.
        let mut fewer = Vec::new();
        play_demo(&pats, &trials(), &|k| k != GOLD_KEY, "en", &|_| {}, &mut |t| fewer.push(t.to_string()));
        assert!(!fewer.join("\n").contains("gold") && fewer.join("\n").contains("Varric"));
        assert!(demo_lines().len() >= seen.len());
    }

    fn trials() -> Vec<Trial> {
        let v: serde_json::Value = serde_json::from_str(super::super::builds::EXTRA).unwrap();
        serde_json::from_value(v["pruefungen"].clone()).unwrap()
    }

    /// Each note at its moment, once per character, each switchable, in three languages.
    #[test]
    fn beginner_notes_at_their_moment() {
        let all = |_: &str| true;
        let mut told = BTreeSet::new();
        let first = due("Lyra", 1, 2, 0, &trials(), &told, &all, "de");
        assert_eq!(first.len(), 1);
        assert!(first[0].1.contains("Varric") && first[0].1.contains("Conquerors of Wraeclast"));
        told.insert(first[0].0.clone());
        let gold = due("Lyra", 1, 5, 0, &trials(), &told, &all, "en");
        assert!(gold.iter().any(|(_, t)| t.contains("resetting passive points costs gold")));
        for (id, _) in gold {
            told.insert(id);
        }
        assert!(due("Lyra", 1, 8, 0, &trials(), &told, &all, "de").is_empty(), "once each");
        // Act 2: the boots; near level 22 the first trial (Sekhemas), marked as preview.
        let a2 = due("Lyra", 2, 16, 0, &trials(), &told, &all, "de");
        assert!(a2.iter().any(|(id, t)| id == "Lyra:boots:2" && t.contains("Bewegungstempo")));
        assert!(!a2.iter().any(|(id, _)| id.contains("trial")), "not yet at level 16");
        for (id, _) in a2 {
            told.insert(id);
        }
        let near = due("Lyra", 2, 20, 0, &trials(), &told, &all, "fr");
        assert!(near.iter().any(|(id, t)| id == "Lyra:trial:1" && t.contains("2 points d’Ascendance") && t.contains("provisoire") && t.contains("niveau de zone 22")), "{near:?}");
        // Another character: all again; switched off: none of that kind.
        assert_eq!(due("Zweit", 1, 2, 0, &trials(), &told, &all, "de").len(), 1);
        let no_league = |k: &str| k != LEAGUE_KEY;
        assert!(due("Zweit", 1, 2, 0, &trials(), &told, &no_league, "de").is_empty());
        // Unknown where or who: nothing.
        assert!(due("", 1, 2, 0, &trials(), &told, &all, "de").is_empty() && due("Lyra", 0, 30, 0, &trials(), &BTreeSet::new(), &all, "de").is_empty());
        // The settings list has each switch (Einstellungen → Spiele).
        let games = include_str!("../../../../public/src/js/loydGames.js");
        assert!(KEYS.iter().all(|k| games.contains(k)), "every note can be switched off");
    }
}
