//! 2.1.37b: the game's own names of the campaign's areas and bosses in
//! German and French (src/data/poe2/names.json, "loyd-poe2-namen"). loyd.gg's
//! route, bosses and area guide come with English names only for now; TEST-29
//! showed "Clearfell" and "Grelwood" in a German game. Every data file is run
//! through `fill` before it is read: a missing German or French name gets the
//! game's, an English name inside a German or French text becomes the game's
//! name in that language, and the names the log may write are known in all
//! three languages (the interludes in a German game, too).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::sync::LazyLock;

use serde_json::Value;

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/names.json");

/// One name in English, German, French (None: not known, left as it is).
#[derive(Debug, Clone)]
pub struct Name {
    pub en: String,
    pub de: Option<String>,
    pub fr: Option<String>,
    pub boss: bool,
}

impl Name {
    pub fn get(&self, lang: &str) -> Option<&str> {
        match lang {
            "de" => self.de.as_deref(),
            "fr" => self.fr.as_deref(),
            "en" => Some(&self.en),
            _ => None,
        }
    }
}

pub static NAMES: LazyLock<Vec<Name>> = LazyLock::new(|| parse(BUILT_IN));

/// 2.1.39: every area name known in all three languages (en, de, fr) – for checks.
pub fn all_areas() -> Vec<(&'static str, &'static str, &'static str)> {
    NAMES.iter().filter(|n| !n.boss).filter_map(|n| Some((n.en.as_str(), n.de.as_deref()?, n.fr.as_deref()?))).collect()
}

pub fn parse(text: &str) -> Vec<Name> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    if v.get("format").and_then(Value::as_str) != Some("loyd-poe2-namen") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (key, boss) in [("areas", false), ("bosses", true)] {
        for row in v.get(key).and_then(Value::as_array).into_iter().flatten() {
            let s = |i: usize| row.get(i).and_then(Value::as_str).map(str::to_string).filter(|x| !x.trim().is_empty());
            if let Some(en) = s(0) {
                out.push(Name { en, de: s(1), fr: s(2), boss });
            }
        }
    }
    out
}

/// Apostrophes as one: the data writes ’, a text may write '.
fn norm(s: &str) -> String {
    s.trim().replace('\'', "’").to_lowercase()
}

/// The name `en` (any apostrophe, any case) in `lang`.
pub fn get(en: &str, lang: &str) -> Option<&'static str> {
    let n = norm(en);
    NAMES.iter().find(|x| norm(&x.en) == n).and_then(|x| x.get(lang))
}

/// An area's name in all three languages, from any of them (the log's).
pub fn area_by_any(name: &str) -> Option<&'static Name> {
    let n = norm(name);
    NAMES.iter().filter(|x| !x.boss).find(|x| [Some(x.en.as_str()), x.de.as_deref(), x.fr.as_deref()].into_iter().flatten().any(|v| norm(v) == n))
}

/// The German or French name without its article, for inside a sentence
/// ("weiter nach Grelwald", not "nach Der Grelwald").
fn bare(name: &str, lang: &str) -> String {
    let arts: &[&str] = match lang {
        "de" => &["Der ", "Die ", "Das "],
        "fr" => &["Le ", "La ", "Les ", "L'", "L’"],
        _ => &[],
    };
    for a in arts {
        if let Some(rest) = name.strip_prefix(a) {
            return rest.to_string();
        }
    }
    name.to_string()
}

/// What to put for an English name found inside a text in `lang`.
fn candidates(lang: &str) -> Vec<(String, String)> {
    let mut c: Vec<(String, String)> = Vec::new();
    for n in NAMES.iter() {
        let Some(to) = n.get(lang) else { continue };
        if to == n.en {
            continue;
        }
        // Areas inside a sentence without the article; bosses as the game names them
        // (French: the article small inside a sentence).
        let inner = if n.boss {
            if lang == "fr" { lower_article(to) } else { to.to_string() }
        } else {
            bare(to, lang)
        };
        for en in [n.en.clone(), n.en.replace('’', "'")] {
            c.push((en.clone(), inner.clone()));
            // "the Grelwood", "Grelwood": the English name without its "The".
            if let Some(rest) = en.strip_prefix("The ") {
                c.push((format!("the {rest}"), inner.clone()));
                c.push((rest.to_string(), inner.clone()));
            }
        }
    }
    c.sort_by_key(|(en, _)| std::cmp::Reverse(en.len()));
    c.dedup_by(|a, b| a.0 == b.0);
    c
}

fn lower_article(s: &str) -> String {
    for (a, b) in [("Le ", "le "), ("La ", "la "), ("Les ", "les "), ("L'", "l'"), ("L’", "l’")] {
        if let Some(rest) = s.strip_prefix(a) {
            return format!("{b}{rest}");
        }
    }
    s.to_string()
}

static CANDIDATES: LazyLock<[(String, Vec<(String, String)>); 2]> = LazyLock::new(|| [("de".into(), candidates("de")), ("fr".into(), candidates("fr"))]);

fn is_word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// English area and boss names inside a German or French text, as the game names
/// them in that language. Whole names only (not inside another word).
pub fn localize(text: &str, lang: &str) -> String {
    let Some((_, cands)) = CANDIDATES.iter().find(|(l, _)| l == lang) else { return text.to_string() };
    // "<boss> besiegen" (a step): the German boss names start with their article in
    // the first case ("Der …"), so the step reads "Besiegen: Der Aufgedunsene Müller".
    if lang == "de" {
        if let Some(who) = text.strip_suffix(" besiegen") {
            if let Some(de) = get(who, "de").filter(|d| d.starts_with("Der ")) {
                return format!("Besiegen: {de}");
            }
        }
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut i = 0;
    let bytes = text.as_bytes();
    while i < text.len() {
        let before = text[..i].chars().next_back();
        let found = if is_word(before) {
            None
        } else {
            cands.iter().find(|(en, _)| text[i..].starts_with(en.as_str()) && !is_word(text[i + en.len()..].chars().next()))
        };
        match found {
            Some((en, to)) => {
                out.push_str(&dative(&out, to, lang));
                i += en.len();
            }
            None => {
                let ch = text[i..].chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8().max(1);
                while i < bytes.len() && !text.is_char_boundary(i) {
                    i += 1;
                }
            }
        }
    }
    out
}

/// German after "zum", "im", "vom", "beim", "zur", "dem": the adjectives of a
/// name take the dative ending ("zum Roten Tal", "zur Verlorenen Stadt").
fn dative(before: &str, name: &str, lang: &str) -> String {
    if lang != "de" || !["zum ", "im ", "vom ", "beim ", "zur ", "dem "].iter().any(|p| before.ends_with(p)) {
        return name.to_string();
    }
    let words: Vec<&str> = name.split(' ').collect();
    let last = words.len().saturating_sub(1);
    words
        .iter()
        .enumerate()
        .map(|(i, w)| if i < last && w.ends_with('e') && w.chars().next().is_some_and(char::is_uppercase) { format!("{w}n") } else { w.to_string() })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether an object is a text in our languages ({"de", "en", "fr"} only).
fn is_text(m: &serde_json::Map<String, Value>) -> bool {
    m.get("en").is_some_and(Value::is_string) && m.keys().all(|k| ["de", "en", "fr"].contains(&k.as_str()))
}

/// The names the log may write, under `key` ("clientNames", "namen"): German and
/// French added from the English ones.
fn add_log_names(m: &mut serde_json::Map<String, Value>) {
    let en: Vec<String> = m.get("en").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    for lang in ["de", "fr"] {
        let mut have: Vec<Value> = m.get(lang).and_then(Value::as_array).cloned().unwrap_or_default();
        for e in &en {
            if let Some(n) = get(e, lang) {
                if !have.iter().any(|h| h.as_str().is_some_and(|h| norm(h) == norm(n))) {
                    have.push(Value::String(n.to_string()));
                }
            }
        }
        if !have.is_empty() {
            m.insert(lang.into(), Value::Array(have));
        }
    }
}

/// Everything a data file says, with the game's German and French names
/// (see the top of this file). Data that is already right stays as it is.
pub fn fill(v: &mut Value) {
    match v {
        Value::Object(m) => {
            if is_text(m) {
                let en = m.get("en").and_then(Value::as_str).unwrap_or("").to_string();
                for lang in ["de", "fr"] {
                    let now = m.get(lang).and_then(Value::as_str).map(str::to_string);
                    let whole = get(&en, lang);
                    let new = match (now, whole) {
                        // No name in this language, or the English one: the game's.
                        (None, Some(w)) => Some(w.to_string()),
                        (Some(n), Some(w)) if n.trim().is_empty() || norm(&n) == norm(&en) => Some(w.to_string()),
                        (Some(n), _) => Some(localize(&n, lang)),
                        (None, None) => None,
                    };
                    if let Some(n) = new {
                        m.insert(lang.into(), Value::String(n));
                    }
                }
                return;
            }
            for (k, x) in m.iter_mut() {
                if k == "clientNames" || k == "namen" {
                    if let Value::Object(names) = x {
                        add_log_names(names);
                    }
                    continue;
                }
                fill(x);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(fill),
        _ => {}
    }
}

/// A data file's text with the names filled in (unchanged if it does not read).
pub fn fill_text(text: &str) -> Option<Value> {
    let mut v: Value = serde_json::from_str(text).ok()?;
    fill(&mut v);
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_read_and_are_the_games() {
        assert!(NAMES.len() > 130, "{}", NAMES.len());
        assert_eq!(get("Clearfell", "de"), Some("Lichtfall"));
        assert_eq!(get("The Grelwood", "de"), Some("Der Grelwald"));
        assert_eq!(get("Jiquani's Sanctum", "de"), Some("Jiquanis Heiligtum"), "any apostrophe");
        assert_eq!(get("The Riverbank", "fr"), Some("La Bordure de la rivière"));
        assert_eq!(area_by_any("Holten-Anwesen").map(|n| n.en.as_str()), Some("Holten Estate"));
        assert_eq!(area_by_any("le bastion des loups").map(|n| n.en.as_str()), Some("Wolvenhold"));
    }

    #[test]
    fn english_names_in_german_texts_become_the_games() {
        assert_eq!(localize("Offener Wald: Beira im vereisten Teil, weiter zum Grelwood.", "de"), "Offener Wald: Beira im vereisten Teil, weiter zum Grelwald.");
        assert_eq!(localize("Enge Tunnel – danach zurück nach Clearfell.", "de"), "Enge Tunnel – danach zurück nach Lichtfall.");
        assert_eq!(localize("Lager: Wegpunkt am Eingang, weiter nach Clearfell.", "de"), "Lager: Wegpunkt am Eingang, weiter nach Lichtfall.");
        assert_eq!(localize("Weiter zum Clearfell Encampment", "de"), "Weiter zum Lichtfall-Lager", "the longest name first");
        assert_eq!(localize("The Bloated Miller besiegen", "de"), "Besiegen: Der Aufgedunsene Müller");
        assert_eq!(localize("Kabala, Constrictor Queen besiegen", "de"), "Kabala, Würgekönigin besiegen");
        assert_eq!(localize("Vaincre The Bloated Miller", "fr"), "Vaincre le Meunier boursouflé");
        assert_eq!(localize("Forêt ouverte : puis le Grelwood.", "fr"), "Forêt ouverte : puis le Grelbois.");
        assert_eq!(localize("Ein Kethal ist kein Keth", "de"), "Ein Kethal ist kein Keth", "only whole names");
        // TEST-29 pictures: "zum Rote Tal" – the dative.
        assert_eq!(localize("Der Fluss führt zum Red Vale.", "de"), "Der Fluss führt zum Roten Tal.");
        assert_eq!(localize("Weiter zur Lost City", "de"), "Weiter zur Verlorenen Stadt");
        assert_eq!(localize("Ins The Red Vale", "de"), "Ins Rote Tal", "no dative: as it is");
        assert_eq!(localize("Weiter zum Grelwood.", "de"), "Weiter zum Grelwald.");
    }

    #[test]
    fn data_without_german_names_gets_them() {
        let mut v = serde_json::json!({
            "areas": [{ "name": { "de": null, "en": "Clearfell", "fr": null }, "clientNames": { "en": ["Clearfell"], "de": [] },
                        "weg": { "de": "Weiter zum Grelwood.", "en": "On to the Grelwood.", "fr": "Puis le Grelwood." } }],
            "gebiete": [{ "namen": { "en": ["Holten Estate"] } }]
        });
        fill(&mut v);
        assert_eq!(v["areas"][0]["name"]["de"], "Lichtfall");
        assert_eq!(v["areas"][0]["name"]["fr"], "La Clairière");
        assert_eq!(v["areas"][0]["clientNames"]["de"][0], "Lichtfall");
        assert_eq!(v["areas"][0]["weg"]["de"], "Weiter zum Grelwald.");
        assert_eq!(v["areas"][0]["weg"]["en"], "On to the Grelwood.", "English stays");
        assert_eq!(v["gebiete"][0]["namen"]["de"][0], "Holten-Anwesen");
        assert_eq!(v["gebiete"][0]["namen"]["fr"][0], "Le Domaine de Holten");
    }

    /// TEST-29: no English area name in a German text, in any data the app ships.
    #[test]
    fn no_english_area_name_in_german_texts() {
        let files = [
            ("route", super::super::route::BUILT_IN_ROUTE),
            ("bosses", super::super::bosses::BUILT_IN),
            ("gebietskarten", super::super::sketches::BUILT_IN),
        ];
        let english: Vec<&Name> = NAMES.iter().filter(|n| !n.boss && n.de.as_deref().is_some_and(|d| d != n.en)).collect();
        for (file, text) in files {
            let v = fill_text(text).expect(file);
            let mut texts = Vec::new();
            collect(&v, "de", &mut texts);
            assert!(!texts.is_empty(), "{file}");
            for t in &texts {
                for n in &english {
                    let bare_en = n.en.strip_prefix("The ").unwrap_or(&n.en);
                    let hit = [n.en.as_str(), bare_en].iter().any(|e| {
                        t.match_indices(e).any(|(i, _)| !is_word(t[..i].chars().next_back()) && !is_word(t[i + e.len()..].chars().next()))
                    });
                    assert!(!hit, "{file}: English \"{}\" in German text: {t}", n.en);
                }
            }
        }
    }

    fn collect(v: &Value, lang: &str, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    if k == lang {
                        if let Some(s) = x.as_str() {
                            out.push(s.to_string());
                        }
                    } else {
                        collect(x, lang, out);
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| collect(x, lang, out)),
            _ => {}
        }
    }
}
