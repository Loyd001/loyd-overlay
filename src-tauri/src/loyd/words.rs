//! 2.1.39: words the app never shows (Loyd's rule: no "Bann" anywhere). The game
//! data (AION 2's German names, `src/data/i18n`, `public/i18n`) stays as it is;
//! only what is shown is changed: "Bann" → "Fessel" (it is a root/restraint in the
//! game: "Root", "Keen Restraint"), "Verbannte" → "Ausgestoßene" ("Exiled"),
//! "Gebannte" → "Gefesselte" ("Rooted"). "Banner" (a flag) stays.
//! The same rule is in `public/src/js/i18n.js` (`loydShown`) for the meter's pages.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

/// A name as it is shown.
pub fn shown(s: &str) -> String {
    if !s.to_lowercase().contains("bann") {
        return s.to_string();
    }
    let mut t = s.to_string();
    for (a, b) in [("Verbannt", "Ausgestoßen"), ("verbannt", "ausgestoßen"), ("Gebannt", "Gefesselt"), ("gebannt", "gefesselt"), ("Scharfer Bann", "Scharfe Fessel")] {
        t = t.replace(a, b);
    }
    // "Bann"/"bann" not followed by "er" (Banner) or "i" (bannière).
    let mut out = String::with_capacity(t.len() + 8);
    let mut rest = t.as_str();
    while let Some(i) = rest.find("ann") {
        let (before, after) = rest.split_at(i);
        let lead = before.chars().last();
        let tail = &after[3..];
        let keep = tail.starts_with("er") || tail.starts_with('i');
        match lead {
            Some(c @ ('B' | 'b')) if !keep => {
                out.push_str(&before[..before.len() - 1]);
                out.push_str(if c == 'B' { "Fessel" } else { "fessel" });
            }
            _ => {
                out.push_str(before);
                out.push_str("ann");
            }
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Is the word there (not "Banner", not French "bannière")?
    fn has_bann(s: &str) -> bool {
        let l = s.to_lowercase();
        l.match_indices("bann").any(|(i, _)| {
            let tail = &l[i + 4..];
            !(tail.starts_with("er") || tail.starts_with('i'))
        })
    }

    fn strings(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::String(s) => out.push(s.clone()),
            serde_json::Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
            serde_json::Value::Object(o) => o.values().for_each(|x| strings(x, out)),
            _ => {}
        }
    }

    #[test]
    fn the_names_shown() {
        assert_eq!(shown("Bann"), "Fessel");
        assert_eq!(shown("Luftbann"), "Luftfessel");
        assert_eq!(shown("Winterbann"), "Winterfessel");
        assert_eq!(shown("Scharfer Bann"), "Scharfe Fessel");
        assert_eq!(shown("Verdächtige Bannvorrichtung"), "Verdächtige Fesselvorrichtung");
        assert_eq!(shown("Verbannter Heiler (Mau)"), "Ausgestoßener Heiler (Mau)");
        assert_eq!(shown("Wachmann (Gefängnis der Verbannten)"), "Wachmann (Gefängnis der Ausgestoßenen)");
        assert_eq!(shown("Gebannte Zuneigung"), "Gefesselte Zuneigung");
        assert_eq!(shown("Kampfbanner (Balaur)"), "Kampfbanner (Balaur)");
        assert_eq!(shown("Banner des Schlachtfelds"), "Banner des Schlachtfelds");
        assert_eq!(shown("Johann"), "Johann");
        assert_eq!(shown("Götterstein: Hecates Bann"), "Götterstein: Hecates Fessel");
    }

    /// No shown text of the game data (AION 2 names in every file the app shows) and none
    /// of our own pages has the word; the meter's pages use the same rule (`loydShown`).
    #[test]
    fn bann_is_nowhere_shown() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut checked = 0;
        for base in ["src/data/i18n", "public/i18n"] {
            for kind in ["abnormals", "npcs", "skills", "dungeons", "ui", "loyd"] {
                for lang in ["de", "en", "fr"] {
                    let p = root.join(base).join(kind).join(format!("{lang}.json"));
                    let Ok(text) = std::fs::read_to_string(&p) else { continue };
                    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
                    let mut all = Vec::new();
                    strings(&v, &mut all);
                    for s in all {
                        assert!(!has_bann(&shown(&s)), "{}: {s} → {}", p.display(), shown(&s));
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 1000, "the game data was read ({checked})");
        // Our own pages and texts: not even in the data.
        for (name, src) in [
            ("poe2/page.html", include_str!("poe2/page.html")),
            ("poe2/item.html", include_str!("poe2/item.html")),
            ("poe2/tour.html", include_str!("poe2/tour.html")),
            ("panel.html", include_str!("panel.html")),
            ("start.html", include_str!("start.html")),
            ("tips.js", include_str!("tips.js")),
            ("features.json", include_str!("../../../src/data/features.json")),
        ] {
            assert!(!has_bann(src), "{name}");
        }
        // The meter's pages: the same rule where the names are loaded.
        let js = std::fs::read_to_string(root.join("public/src/js/i18n.js")).unwrap();
        for part in ["loydShown", "/Bann(?!er|i)/g", "/bann(?!er|i)/g", "Ausgestoßen", "Gefesselt", "Scharfe Fessel"] {
            assert!(js.contains(part), "i18n.js: {part}");
        }
    }
}
