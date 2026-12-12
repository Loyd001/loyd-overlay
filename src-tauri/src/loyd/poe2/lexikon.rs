//! 2.1.47 (Block 5): the app as a door to loyd.gg – "Mehr auf loyd.gg" in the item check opens the
//! German page of a unique or a gem (loyd.gg's own lexicon, never another wiki; names and slugs in
//! `src/data/poe2/lexikon-links.json`, made by `src/loyd/lexikon/make-lexikon.cjs`), and every
//! loyd.gg page the app opens says where it came from (`?von=app`).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::sync::OnceLock;

use serde_json::Value;

use super::items::{Item, Rarity};

pub const DATA: &str = include_str!("../../../../src/data/poe2/lexikon-links.json");

fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(DATA).unwrap_or_default())
}

/// The loyd.gg page of a unique or a gem, in the player's language; None: loyd.gg has none.
pub fn page_for(item: &Item, lang: &str) -> Option<String> {
    let (list, kind) = match item.rarity {
        Rarity::Unique => ("uniques", "uniques"),
        Rarity::Gem => ("gemmen", "gemmen"),
        _ => return None,
    };
    let slug = data()[list][item.name.trim().to_lowercase()].as_str()?;
    let slug: String = slug.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let prefix = match lang {
        "en" => "/en",
        "fr" => "/fr",
        _ => "",
    };
    Some(from_app(&format!("https://loyd.gg{prefix}/poe2/{kind}/{slug}")))
}

/// 2.1.47: a path the app may open on loyd.gg ("/poe2/…", letters, digits, "-" and "/").
pub fn path_ok(p: &str) -> bool {
    p.starts_with("/poe2/") && p.len() <= 80 && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '/')
}

/// 2.1.47: a loyd.gg page in the player's language (from the app).
pub fn url_of(path: &str, lang: &str) -> Option<String> {
    let prefix = match lang {
        "en" => "/en",
        "fr" => "/fr",
        _ => "",
    };
    path_ok(path).then(|| from_app(&format!("https://loyd.gg{prefix}{path}")))
}

/// 2.1.47: the Ascendancy's page on loyd.gg ("/poe2/klassen/witch/infernalist"), when it has one.
pub fn asc_page(cls: &str, asc_en: &str) -> Option<String> {
    let slug: String = asc_en.trim().to_lowercase().replace(' ', "-").chars().filter(|c| c.is_ascii_lowercase() || *c == '-').collect();
    let key = format!("{}/{slug}", cls.trim().to_lowercase());
    data()["aszendenzen"].as_array()?.iter().any(|x| x.as_str() == Some(key.as_str())).then(|| format!("/poe2/klassen/{key}"))
}

/// A loyd.gg page opened from the app: `von=app` added (not for its data or API, nor twice).
pub fn from_app(url: &str) -> String {
    let page = url.starts_with("https://loyd.gg/") && !url.starts_with("https://loyd.gg/data/") && !url.starts_with("https://loyd.gg/api/");
    if !page || url.contains("von=app") {
        return url.to_string();
    }
    let (base, frag) = url.split_once('#').map_or((url, None), |(b, f)| (b, Some(f)));
    let sep = if base.contains('?') { '&' } else { '?' };
    match frag {
        Some(f) => format!("{base}{sep}von=app#{f}"),
        None => format!("{base}{sep}von=app"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_say_they_came_from_the_app() {
        assert_eq!(from_app("https://loyd.gg/poe2/sekhemas"), "https://loyd.gg/poe2/sekhemas?von=app");
        assert_eq!(from_app("https://loyd.gg/poe2/passivbaum?build=x&stufe=5"), "https://loyd.gg/poe2/passivbaum?build=x&stufe=5&von=app");
        assert_eq!(from_app("https://loyd.gg/poe2/bosse/kabala#tipps"), "https://loyd.gg/poe2/bosse/kabala?von=app#tipps");
        assert_eq!(from_app("https://loyd.gg/poe2?von=app"), "https://loyd.gg/poe2?von=app", "not twice");
        assert_eq!(from_app("https://loyd.gg/data/poe2/builds.json"), "https://loyd.gg/data/poe2/builds.json", "data: never");
        assert_eq!(from_app("https://www.twitch.tv/loyd"), "https://www.twitch.tv/loyd", "other sites: untouched");
    }

    #[test]
    fn links_to_loyd_gg_pages() {
        assert_eq!(asc_page("witch", "Infernalist").as_deref(), Some("/poe2/klassen/witch/infernalist"));
        assert_eq!(asc_page("mercenary", "Gemling Legionnaire").as_deref(), Some("/poe2/klassen/mercenary/gemling-legionnaire"));
        assert_eq!(asc_page("witch", "Nobody"), None);
        assert_eq!(url_of("/poe2/sekhemas", "fr").as_deref(), Some("https://loyd.gg/fr/poe2/sekhemas?von=app"));
        assert!(url_of("/poe2/../x", "de").is_none() && url_of("https://evil", "de").is_none() && url_of("/poe2/a?b=c", "de").is_none());
    }

    #[test]
    fn a_unique_or_a_gem_has_its_german_page() {
        let stats = super::super::items::Stats::parse(super::super::items::BUILT_IN).unwrap();
        let _ = stats;
        let uq = super::super::items::parse("Gegenstandsklasse: Ringe\nSeltenheit: Einzigartig\nAb Aeterno\nGroße Beinschienen\n--------\nGegenstandsstufe: 70\n").unwrap();
        assert_eq!(page_for(&uq, "de").as_deref(), Some("https://loyd.gg/poe2/uniques/ab-aeterno?von=app"));
        assert_eq!(page_for(&uq, "en").as_deref(), Some("https://loyd.gg/en/poe2/uniques/ab-aeterno?von=app"));
        let rare = super::super::items::parse("Gegenstandsklasse: Ringe\nSeltenheit: Selten\nAb Aeterno\nRubinring\n--------\nGegenstandsstufe: 70\n").unwrap();
        assert_eq!(page_for(&rare, "de"), None, "only uniques and gems");
        assert!(data()["gemmen"]["verweilender fluch"].as_str() == Some("abiding-hex"), "German names too");
    }
}
