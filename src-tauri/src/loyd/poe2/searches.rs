//! Such-Texte (2.1.31): ready texts for the game's search box (stash and
//! vendor, Ctrl+F then Ctrl+V), in the game's language, each at most
//! `hints::VENDOR_MAX` characters. Pieces of GGG's own modifier texts (the
//! test checks each piece against the trade site's texts), joined with "|".
//! One click copies one text; nothing is typed into the game.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use serde_json::{Value, json};

use super::hints::VENDOR_MAX;

/// id, then the pieces in en, de, fr.
const SEARCHES: [(&str, [&str; 3]); 7] = [
    ("move", ["movement sp", "bewegungsgesch", "de déplacement"]),
    ("lifeRes", ["maximum life|resistance", "maximalem leben|widerstand", "vie maximale|résistance"]),
    ("es", ["maximum energy shield", "maximalem energieschild", "bouclier d'énergie maximal"]),
    ("res", ["resistance", "widerstand", "résistance"]),
    ("spirit", ["to spirit", "zu wille", "d'esprit"]),
    ("rarity", ["rarity of items", "seltenheit gefundener", "rareté des objets"]),
    ("wayDanger", ["less recovery|penetrates", "weniger lebens|durchdringt", "perte de récupération|pénétration des"]),
];

fn piece(lang: &str, p: &[&str; 3]) -> String {
    match lang {
        "de" => p[1],
        "fr" => p[2],
        _ => p[0],
    }
    .to_string()
}

/// The list for the window: the build's vendor text first (when there is
/// one), then the fixed ones; `game`: the game's language (texts), `lang`:
/// the app's (titles are the page's).
pub fn list(build_text: Option<String>, game: &str) -> Value {
    let mut out: Vec<Value> = Vec::new();
    if let Some(b) = build_text.filter(|b| b.len() > 2) {
        out.push(json!({ "id": "build", "text": b }));
    }
    for (id, p) in SEARCHES.iter() {
        let text = format!("\"{}\"", piece(game, p));
        if text.chars().count() <= VENDOR_MAX {
            out.push(json!({ "id": id, "text": text }));
        }
    }
    json!(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each piece is part of a modifier text GGG writes in that language.
    #[test]
    fn search_pieces_are_ggg_texts() {
        let v: Value = serde_json::from_str(include_str!("../../../../src/data/poe2/trade-stats.json")).unwrap();
        for (li, lang) in ["en", "de", "fr"].iter().enumerate() {
            let texts: Vec<String> = v[*lang].as_array().unwrap().iter().filter_map(|r| r[2].as_str()).map(|t| t.to_lowercase()).collect();
            for (id, p) in SEARCHES.iter() {
                for part in p[li].split('|') {
                    assert!(texts.iter().any(|t| t.contains(part)), "{lang} {id}: \"{part}\" is in no official text");
                }
            }
        }
        let l = list(Some("\"x|y\"".into()), "de");
        assert_eq!(l[0]["id"], "build");
        assert!(l.as_array().unwrap().iter().all(|x| x["text"].as_str().unwrap().chars().count() <= VENDOR_MAX));
        assert_eq!(l.as_array().unwrap().len(), SEARCHES.len() + 1);
    }
}
