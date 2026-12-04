//! "Jetzt ausweichen": what bosses say lands in Client.txt (their name, a
//! colon, the line). Some lines come right before an attack or start a
//! phase (Count Geonor's poem: he leaps after each line). Such a line shows
//! a short, large note for a few seconds (`callout.html`, a window of its
//! own over the game, clicks pass through).
//!
//! Only Client.txt, as everything else: no screen, no game memory. A boss's
//! line is compared with the list in `callouts.json` (built in; later also
//! from loyd.gg) and forgotten; nothing anyone says is kept or sent.
//! Entries with `"aktiv": false` are candidates not yet checked in a fight:
//! listed, never shown.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::Path;

use serde::Deserialize;

use super::route::{fetch_first, keep, Text};

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/callouts.json");
pub const URLS: [&str; 2] = ["https://loyd.gg/data/poe2/callouts.json", "https://poe2-hub.loyd-gg.pages.dev/data/poe2/callouts.json"];

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Callout {
    /// The boss (its route step id), for people reading the file.
    pub boss: String,
    /// Who says it, per game language: the name as Client.txt writes it.
    pub speaker: std::collections::BTreeMap<String, Vec<String>>,
    /// The lines, per game language.
    pub says: std::collections::BTreeMap<String, Vec<String>>,
    /// "start": the line begins with it; else the whole line.
    #[serde(rename = "match")]
    pub match_: String,
    /// The note, per overlay language.
    pub hint: serde_json::Value,
    /// How long it shows, ms.
    pub ms: Option<i64>,
    /// Checked in a fight; false: a candidate, never shown.
    pub aktiv: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Callouts {
    pub callouts: Vec<Callout>,
}

/// Lines compared as the game writes them, give or take spaces and the
/// kind of dots ("…" or "...").
fn norm(s: &str) -> String {
    s.replace('…', "...").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

impl Callouts {
    pub fn parse(text: &str) -> Option<Self> {
        serde_json::from_str::<Callouts>(text).ok().filter(|c| !c.callouts.is_empty())
    }

    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("poe2-callouts.json"))
            .ok()
            .and_then(|t| Self::parse(&t))
            .or_else(|| Self::parse(BUILT_IN))
            .unwrap_or_default()
    }

    /// The note for what `speaker` said, in `lang`, and for how long.
    pub fn check(&self, speaker: &str, line: &str, lang: &str) -> Option<(String, i64)> {
        let (sp, ln) = (norm(speaker), norm(line));
        self.callouts.iter().filter(|c| c.aktiv.unwrap_or(true)).find_map(|c| {
            let who = c.speaker.values().flatten().any(|s| norm(s) == sp);
            let said = c.says.values().flatten().any(|s| {
                let s = norm(s);
                if c.match_ == "start" { ln.starts_with(&s) } else { ln == s }
            });
            if !(who && said) {
                return None;
            }
            let hint = Text::from(Some(&c.hint));
            Some((hint.get(lang)?.to_string(), c.ms.unwrap_or(3_000).clamp(1_000, 6_000)))
        })
    }

    pub fn active(&self) -> usize {
        self.callouts.iter().filter(|c| c.aktiv.unwrap_or(true)).count()
    }
}

/// Fetch from loyd.gg when it offers the file; Ok(true): a new copy kept.
pub fn download(dir: &Path) -> Result<bool, String> {
    let text = fetch_first(&URLS, |t| Callouts::parse(t).is_some())?;
    keep(dir, "poe2-callouts.json", &text)
}

/// A line someone in the game says: "Name: text" (no chat channel sign).
/// Only compared with `Callouts`, never kept.
pub fn speech(message: &str) -> Option<(&str, &str)> {
    if message.starts_with(['#', '$', '%', '&', '@', ':']) {
        return None;
    }
    let (who, what) = message.split_once(": ")?;
    (!who.is_empty() && who.len() <= 60 && !what.trim().is_empty()).then_some((who, what))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geonors_poem_and_asinias_bone_prison() {
        let c = Callouts::parse(BUILT_IN).expect("built-in callouts");
        let geonor = "Geonor, der verderbte Wolf";
        let (first, ms) = c.check(geonor, "Ihr werdet gejagt …", "de").expect("phase 2 starts");
        assert!(first.contains("Zeile") && ms >= 3_000, "{first}");
        let (next, short) = c.check(geonor, "Reißzahn, Gebiss und Klaue ...", "de").expect("each line: dodge");
        assert!(next.contains("Ausweichen") && short < ms);
        assert!(c.check("Asinia, die Gemahlin des Prätors", "Ein Gefängnis aus Knochen! Und jetzt … haltet still!", "en").is_some());
        assert!(c.check(geonor, "Eissturm.", "de").is_none(), "a candidate, not checked in a fight: never shown");
        assert!(c.check("Spieler123", "Ihr werdet gejagt …", "de").is_none(), "someone else saying it: nothing");
    }

    #[test]
    fn a_boss_line_is_told_apart_from_chat() {
        assert_eq!(speech("Graf Geonor: Leichte Beute!"), Some(("Graf Geonor", "Leichte Beute!")));
        assert_eq!(speech("#Spieler: hallo"), None, "global chat");
        assert_eq!(speech("@From Spieler: hi"), None, "whisper");
        assert_eq!(speech(": Loydd (Hexe) hat Stufe 2 erreicht."), None);
    }

    /// Your Client.txt (private): how often the notes would have come.
    /// `A2_POE2_CLIENT_TXT=<copy> cargo test … callouts_on_a_real_client_txt -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn callouts_on_a_real_client_txt() {
        let Ok(path) = std::env::var("A2_POE2_CLIENT_TXT") else { return };
        let text = String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
        let c = Callouts::parse(BUILT_IN).unwrap();
        let mut fired = std::collections::BTreeMap::<String, usize>::new();
        for line in text.lines() {
            let Some((who, what)) = super::super::parser::message(line).and_then(speech) else { continue };
            if let Some((hint, _)) = c.check(who, what, "de") {
                *fired.entry(hint).or_default() += 1;
            }
        }
        println!("notes that would have shown: {fired:?}");
        assert!(!fired.is_empty());
    }

    #[test]
    fn every_active_note_in_three_languages() {
        let c = Callouts::parse(BUILT_IN).unwrap();
        for x in c.callouts.iter().filter(|x| x.aktiv.unwrap_or(true)) {
            for lang in ["de", "en", "fr"] {
                assert!(x.hint.get(lang).and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty()), "{} {lang}", x.boss);
            }
        }
        assert!(c.active() >= 3);
    }
}
