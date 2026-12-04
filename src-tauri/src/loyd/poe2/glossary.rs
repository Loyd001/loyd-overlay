//! Terms German ↔ English (↔ French) with a short explanation, for the
//! overlay's search box. From loyd.gg's `glossary.json` (kept as
//! `poe2-glossary.json`), else the copy built in.
//!
//! Format: `{ "version": 1, "terms": [ { "de": "…", "en": "…", "fr": "…",
//! "explain": { "de": "…", "en": "…" } } ] }`
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::Path;

use serde::Deserialize;

use super::route::{fetch_first, keep};

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/glossary.json");
pub const URLS: [&str; 2] = [
    "https://loyd.gg/data/poe2/glossary.json",
    "https://poe2-hub.loyd-gg.pages.dev/data/poe2/glossary.json",
];

#[derive(Debug, Clone, Default, Deserialize, serde::Serialize, PartialEq)]
pub struct Term {
    #[serde(default)]
    pub de: Option<String>,
    #[serde(default)]
    pub en: Option<String>,
    #[serde(default)]
    pub fr: Option<String>,
    #[serde(default)]
    pub explain: std::collections::BTreeMap<String, Option<String>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Glossary {
    #[serde(default)]
    pub terms: Vec<Term>,
}

impl Glossary {
    pub fn parse(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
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
}
