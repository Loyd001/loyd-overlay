//! Terms German ↔ English (↔ French) with a short explanation, for the
//! overlay's search box. From loyd.gg's `glossary.json` (kept as
//! `poe2-glossary.json`), else the copy built in.
//!
//! Format (loyd.gg, Dec 2026): `{ "format", "version", "cats", "terms": [
//! { "id", "cat", "name": { "de", "en", "fr" }, "text": { "de", "en", "fr" },
//! "deGeprueft": bool } ] }`. The first draft (`de`/`en`/`fr`/`explain`
//! on the term) reads too. A German name not yet checked against the game
//! (`deGeprueft: false`) is marked on the card.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::Path;

use serde_json::Value;

use super::route::{fetch_first, keep};

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/glossary.json");
pub const URLS: [&str; 2] = [
    "https://loyd.gg/data/poe2/glossary.json",
    "https://poe2-hub.loyd-gg.pages.dev/data/poe2/glossary.json",
];

#[derive(Debug, Clone, Default, serde::Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Term {
    pub de: Option<String>,
    pub en: Option<String>,
    pub fr: Option<String>,
    pub explain: std::collections::BTreeMap<String, Option<String>>,
    /// The German name checked against the game (else marked "unchecked").
    pub de_checked: bool,
    pub cat: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Glossary {
    pub terms: Vec<Term>,
}

impl Term {
    fn from(v: &Value) -> Option<Term> {
        let text = |o: Option<&Value>, lang: &str| {
            o.and_then(|o| o.get(lang)).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
        };
        // Names under "name", or on the term itself (first draft).
        let names = v.get("name").filter(|n| n.is_object()).unwrap_or(v);
        let explain_src = v.get("text").filter(|n| n.is_object()).or_else(|| v.get("explain"));
        let t = Term {
            de: text(Some(names), "de"),
            en: text(Some(names), "en"),
            fr: text(Some(names), "fr"),
            explain: ["de", "en", "fr"].iter().filter_map(|l| text(explain_src, l).map(|x| (l.to_string(), Some(x)))).collect(),
            de_checked: v.get("deGeprueft").and_then(Value::as_bool).unwrap_or(true),
            cat: v.get("cat").and_then(Value::as_str).map(str::to_string),
        };
        (t.de.is_some() || t.en.is_some() || t.fr.is_some()).then_some(t)
    }
}

impl Glossary {
    pub fn parse(text: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        let terms = v.get("terms")?.as_array()?.iter().filter_map(Term::from).collect();
        Some(Glossary { terms })
    }

    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("poe2-glossary.json"))
            .ok()
            .and_then(|t| Self::parse(&t))
            .filter(|g| !g.terms.is_empty())
            .or_else(|| Self::parse(BUILT_IN))
            .unwrap_or_default()
    }

    /// Up to `max` terms with `query` in any of their names, those that
    /// start with it first.
    pub fn search(&self, query: &str, max: usize) -> Vec<&Term> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let names = |t: &Term| [&t.de, &t.en, &t.fr].into_iter().flatten().map(|n| n.to_lowercase()).collect::<Vec<_>>();
        let mut hits: Vec<(bool, &Term)> = self
            .terms
            .iter()
            .filter_map(|t| {
                let n = names(t);
                n.iter().any(|x| x.contains(&q)).then(|| (n.iter().any(|x| x.starts_with(&q)), t))
            })
            .collect();
        hits.sort_by_key(|(starts, _)| !*starts);
        hits.into_iter().take(max).map(|(_, t)| t).collect()
    }
}

/// Fetch the glossary from loyd.gg; Ok(true) when a new copy was kept.
pub fn download(dir: &Path) -> Result<bool, String> {
    let text = fetch_first(&URLS, |t| Glossary::parse(t).is_some_and(|g| !g.terms.is_empty()))?;
    keep(dir, "poe2-glossary.json", &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_every_language_starts_first() {
        let g = Glossary::parse(r#"{ "terms": [
          { "de": "Kälteresistenz", "en": "Cold Resistance", "explain": { "de": "Weniger Kälteschaden" } },
          { "de": "Widerstand", "en": "Resistance" } ] }"#).unwrap();
        assert_eq!(g.search("resist", 5).len(), 2);
        assert_eq!(g.search("resist", 5)[0].de.as_deref(), Some("Widerstand"), "starts with it first");
        assert_eq!(g.search("KÄLTE", 5).len(), 1);
        assert!(g.search("", 5).is_empty());
        assert!(Glossary::parse(BUILT_IN).is_some());
    }

    /// loyd.gg's format: names and texts per language, German names not
    /// yet checked marked.
    #[test]
    fn reads_the_loyd_gg_format() {
        let g = Glossary::parse(r#"{ "format": "loyd-poe2-glossary", "version": 1, "cats": [], "terms": [
          { "id": "es", "cat": "defense", "name": { "de": "Energieschild", "en": "Energy Shield", "fr": "Bouclier d'énergie" },
            "text": { "de": "Schützt vor dem Leben.", "en": "Protects life." }, "deGeprueft": false },
          { "id": "x", "name": { "de": "Rüstung", "en": "Armour" }, "text": { "de": "Weniger Treffer." }, "deGeprueft": true } ] }"#).unwrap();
        let es = g.search("energie", 5)[0];
        assert_eq!(es.en.as_deref(), Some("Energy Shield"));
        assert!(!es.de_checked, "unchecked German name");
        assert_eq!(es.explain.get("de").cloned().flatten().as_deref(), Some("Schützt vor dem Leben."));
        assert!(g.search("armour", 5)[0].de_checked);
        assert_eq!(g.search("bouclier", 5).len(), 1, "French too");
    }

    /// The real list (`A2_POE2_GLOSSARY=<glossary.json> cargo test … real_glossary -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn real_glossary() {
        let Ok(path) = std::env::var("A2_POE2_GLOSSARY") else { return };
        let g = Glossary::parse(&std::fs::read_to_string(path).unwrap()).expect("reads");
        let unchecked = g.terms.iter().filter(|t| !t.de_checked).count();
        println!("terms {}, German unchecked {unchecked}", g.terms.len());
        for q in ["rüstung", "energy", "kälte", "flask", "Fläschchen", "ascend"] {
            println!("{q}: {:?}", g.search(q, 3).iter().map(|t| format!("{:?}/{:?}", t.de, t.en)).collect::<Vec<_>>());
        }
        assert!(g.terms.len() > 50);
    }
}
