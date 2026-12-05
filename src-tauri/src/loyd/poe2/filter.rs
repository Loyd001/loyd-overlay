//! "loyd.gg Leveling-Filter": our own simple loot filter for the campaign,
//! written with the game's own item filter function (no other filter copied).
//!
//! - Lights up: all currency (the valuable ones larger, with a sound, a beam
//!   and a minimap icon), uniques, rares, uncut gems, boots; with a build,
//!   pieces of its defence (energy shield / armour / evasion) a little.
//! - Hides nothing: only `Show` blocks. Plain normal and magic items get
//!   smaller after the first areas, never hidden; currency and quest items
//!   always show.
//! - One file of our own, `loydgg-leveling.filter`, in
//!   Dokumente\My Games\Path of Exile 2 (no other file is touched). Written
//!   again when the build changes; then "im Spiel Filter neu laden".
//! - Only keywords from GGG's filter reference (pathofexile.com/item-filter/
//!   about); class names only as parts every client has ("Currency" matches
//!   "Stackable Currency", "Boots"); base names from GGG's trade site
//!   (trade-static.json). `check` proves that before the file is written.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::{Path, PathBuf};

pub const FILE: &str = "loydgg-leveling.filter";
/// The first line: the file is ours (written again only then).
pub const MARK: &str = "# loyd.gg Leveling-Filter";
/// Settings → "Leveling-Filter installieren": its value changes with each press.
pub const INSTALL_KEY: &str = "loyd.poe2.filterInstall";

const TOP: [&str; 6] = ["Mirror of Kalandra", "Divine Orb", "Orb of Annulment", "Perfect Jeweller's Orb", "Perfect Exalted Orb", "Fracturing Orb"];
const GOOD: [&str; 12] = [
    "Exalted Orb", "Greater Exalted Orb", "Chaos Orb", "Greater Chaos Orb", "Regal Orb", "Greater Regal Orb",
    "Orb of Alchemy", "Vaal Orb", "Gemcutter's Prism", "Greater Jeweller's Orb", "Lesser Jeweller's Orb", "Orb of Chance",
];

/// Where PoE2 reads filters: Dokumente\My Games\Path of Exile 2.
pub fn folder() -> Option<PathBuf> {
    crate::loyd::documents_dir().map(|d| d.join("My Games").join("Path of Exile 2"))
}

fn names(list: &[&str]) -> String {
    list.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(" ")
}

/// The filter for a build that wants `want` (tags as builds.rs), named `build`.
pub fn text(want: &[String], build: Option<&str>) -> String {
    let mut f = String::new();
    let mut add = |s: &str| {
        f.push_str(s);
        f.push('\n');
    };
    add(MARK);
    add("# DE: Einfacher Filter fürs Leveln von loyd.gg. Hebt Währung, Uniques, Seltenes, Gemmen und Stiefel hervor.");
    add("#     Versteckt nichts: normale und magische Items werden nach den ersten Gebieten nur kleiner.");
    add("# EN: Simple leveling filter by loyd.gg. Highlights currency, uniques, rares, gems and boots.");
    add("#     Hides nothing: normal and magic items only get smaller after the first areas.");
    add("# Geschrieben von der loyd.gg App – Änderungen hier werden beim nächsten Build-Wechsel überschrieben.");
    if let Some(b) = build {
        add(&format!("# Build: {b}"));
    }
    add("");
    add("# Wertvolle Währung / valuable currency");
    add("Show");
    add("    Class \"Currency\"");
    add(&format!("    BaseType == {}", names(&TOP)));
    add("    SetFontSize 45");
    add("    SetTextColor 255 0 0 255");
    add("    SetBorderColor 255 0 0 255");
    add("    SetBackgroundColor 255 255 255 255");
    add("    PlayAlertSound 6 300");
    add("    PlayEffect Red");
    add("    MinimapIcon 0 Red Star");
    add("");
    add("# Gute Währung / good currency");
    add("Show");
    add("    Class \"Currency\"");
    add(&format!("    BaseType == {}", names(&GOOD)));
    add("    SetFontSize 42");
    add("    SetTextColor 255 255 255 255");
    add("    SetBorderColor 255 207 0 255");
    add("    SetBackgroundColor 120 60 0 240");
    add("    PlayAlertSound 2 200");
    add("    PlayEffect Yellow");
    add("    MinimapIcon 1 Yellow Circle");
    add("");
    add("# Ungeschliffene Gemmen / uncut gems");
    add("Show");
    add("    BaseType \"Uncut\"");
    add("    SetFontSize 40");
    add("    SetTextColor 20 240 240 255");
    add("    SetBorderColor 20 240 240 255");
    add("    PlayAlertSound 4 150");
    add("    PlayEffect Cyan");
    add("    MinimapIcon 1 Cyan Triangle");
    add("");
    add("# Alle andere Währung (nie versteckt) / all other currency (never hidden)");
    add("Show");
    add("    Class \"Currency\"");
    add("    SetFontSize 38");
    add("    SetTextColor 255 207 132 255");
    add("    SetBorderColor 255 207 132 255");
    add("    MinimapIcon 2 White Circle");
    add("");
    add("# Uniques");
    add("Show");
    add("    Rarity Unique");
    add("    SetFontSize 42");
    add("    SetTextColor 175 96 37 255");
    add("    SetBorderColor 175 96 37 255");
    add("    SetBackgroundColor 20 10 0 240");
    add("    PlayAlertSound 3 200");
    add("    PlayEffect Brown");
    add("    MinimapIcon 1 Brown Star");
    add("");
    add("# Stiefel (Bewegungstempo!) / boots (movement speed!)");
    add("Show");
    add("    Class \"Boots\"");
    add("    Rarity Magic Rare");
    add("    SetFontSize 40");
    add("    SetBorderColor 0 200 120 255");
    add("    MinimapIcon 2 Green Kite");
    add("");
    // The build's defence: its rares a little brighter, early normal/magic ones visible.
    let defence: Vec<(&str, &str)> = [("es", "BaseEnergyShield"), ("armour", "BaseArmour"), ("evasion", "BaseEvasion")]
        .into_iter()
        .filter(|(t, _)| want.iter().any(|w| w == t))
        .collect();
    for (_, cond) in &defence {
        add(&format!("# Seltenes für deinen Build ({cond}) / rares for your build"));
        add("Show");
        add("    Rarity Rare");
        add(&format!("    {cond} > 0"));
        add("    SetFontSize 40");
        add("    SetTextColor 255 255 119 255");
        add("    SetBorderColor 94 231 255 255");
        add("    MinimapIcon 2 Yellow Diamond");
        add("");
    }
    add("# Seltene Items / rares");
    add("Show");
    add("    Rarity Rare");
    add("    SetFontSize 38");
    add("    SetTextColor 255 255 119 255");
    add("    SetBorderColor 255 255 119 255");
    add("    MinimapIcon 2 Yellow Diamond");
    add("");
    for (_, cond) in &defence {
        add(&format!("# Früh: Teile für deinen Build ({cond}) / early: pieces for your build"));
        add("Show");
        add("    Rarity Normal Magic");
        add(&format!("    {cond} > 0"));
        add("    AreaLevel < 30");
        add("    SetFontSize 34");
        add("    SetBorderColor 94 231 255 200");
        add("");
    }
    add("# Ganz am Anfang: alles normal groß / at the very start: everything normal size");
    add("Show");
    add("    Rarity Normal Magic");
    add("    AreaLevel < 15");
    add("    SetFontSize 32");
    add("");
    add("# Danach: normale und magische Items dezent (klein, nie versteckt) / after: plain items small, never hidden");
    add("Show");
    add("    Rarity Normal Magic");
    add("    AreaLevel >= 15");
    add("    SetFontSize 24");
    add("    SetBackgroundColor 0 0 0 120");
    add("");
    add("# Alles andere wie im Spiel / everything else as the game shows it");
    add("Show");
    f
}

const COLOURS: [&str; 11] = ["Red", "Green", "Blue", "Brown", "White", "Yellow", "Cyan", "Grey", "Orange", "Pink", "Purple"];
const SHAPES: [&str; 12] = ["Circle", "Diamond", "Hexagon", "Square", "Star", "Triangle", "Cross", "Moon", "Raindrop", "Kite", "Pentagon", "UpsideDownHouse"];
const CLASSES: [&str; 2] = ["Currency", "Boots"];

/// The filter checked against GGG's filter reference (keywords, value
/// ranges) and the base names against the trade site's list: Err with the
/// line when anything would not load.
pub fn check(text: &str) -> Result<(), String> {
    let bases: serde_json::Value = serde_json::from_str(include_str!("../../../../src/data/poe2/trade-static.json")).map_err(|e| e.to_string())?;
    let known = |n: &str| n == "Uncut" || bases["en"].get(n).is_some();
    let mut in_block = false;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        let err = |m: &str| Err(format!("line {}: {m}: {raw}", i + 1));
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "Show" {
            in_block = true;
            continue;
        }
        if line.starts_with("Hide") {
            return err("no Hide: the filter hides nothing");
        }
        if !in_block {
            return err("outside a block");
        }
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        let ints = |n: usize| -> Option<Vec<i64>> {
            let v: Vec<i64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            (v.len() == n && rest.split_whitespace().count() == n).then_some(v)
        };
        let quoted = |s: &str| -> Option<Vec<String>> {
            let parts: Vec<&str> = s.split('"').collect();
            (parts.len() >= 3 && parts.len() % 2 == 1 && parts.iter().step_by(2).all(|p| p.trim().is_empty()))
                .then(|| parts.iter().skip(1).step_by(2).map(|p| p.to_string()).collect())
        };
        let compare = |s: &str| -> bool {
            let mut w = s.split_whitespace();
            matches!((w.next(), w.next(), w.next()), (Some(op), Some(n), None) if ["<", "<=", ">", ">=", "=", "=="].contains(&op) && n.parse::<u32>().is_ok())
        };
        let ok = match key {
            "Class" => quoted(rest).is_some_and(|v| v.iter().all(|c| CLASSES.contains(&c.as_str()))),
            "BaseType" => quoted(rest.trim_start_matches("==").trim()).is_some_and(|v| v.iter().all(|n| known(n))),
            "Rarity" => !rest.is_empty() && rest.split_whitespace().all(|r| ["Normal", "Magic", "Rare", "Unique"].contains(&r)),
            "AreaLevel" | "ItemLevel" | "BaseEnergyShield" | "BaseArmour" | "BaseEvasion" => compare(rest),
            "SetFontSize" => ints(1).is_some_and(|v| (1..=45).contains(&v[0])),
            "SetTextColor" | "SetBorderColor" | "SetBackgroundColor" => (ints(3).or_else(|| ints(4))).is_some_and(|v| v.iter().all(|c| (0..=255).contains(c))),
            "PlayAlertSound" => ints(2).is_some_and(|v| (1..=16).contains(&v[0]) && (0..=300).contains(&v[1])),
            "PlayEffect" => {
                let w: Vec<&str> = rest.split_whitespace().collect();
                !w.is_empty() && w.len() <= 2 && COLOURS.contains(&w[0]) && (w.len() == 1 || w[1] == "Temp")
            }
            "MinimapIcon" => {
                let w: Vec<&str> = rest.split_whitespace().collect();
                w.len() == 3 && w[0].parse::<u8>().is_ok_and(|s| s <= 2) && COLOURS.contains(&w[1]) && SHAPES.contains(&w[2])
            }
            _ => return err("unknown keyword"),
        };
        if !ok {
            return err("bad value");
        }
    }
    Ok(())
}

/// Ours (written by the app): its first line.
pub fn ours(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t.starts_with(MARK))
}

/// Install (or write again) our file; only ever our own file. The path.
pub fn write(want: &[String], build: Option<&str>) -> Result<PathBuf, String> {
    let text = text(want, build);
    check(&text)?;
    let dir = folder().ok_or("no Documents folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(FILE);
    if path.exists() && !ours(&path) {
        return Err("a file of that name that is not ours".into());
    }
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        crate::atomic_file::write(&path, text.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// Installed already (then a build change writes it again).
pub fn installed() -> bool {
    folder().is_some_and(|d| ours(&d.join(FILE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_loads_and_hides_nothing() {
        let plain = text(&[], None);
        check(&plain).unwrap();
        let es = text(&["es".into(), "int".into(), "minion".into()], Some("Infernalistin"));
        check(&es).unwrap();
        assert!(es.contains("BaseEnergyShield > 0") && !es.contains("BaseArmour"), "the build's defence only");
        assert!(es.contains("# Build: Infernalistin"));
        assert!(!es.lines().any(|l| l.trim_start().starts_with("Hide")), "never hides");
        // Currency comes first (never made small by a later block).
        let first_plain = es.find("Rarity Normal Magic").unwrap();
        assert!(es.find("Class \"Currency\"").unwrap() < first_plain);
        // The check finds what would not load.
        assert!(check("Show\n    SetFontSize 99\n").is_err());
        assert!(check("Show\n    BaseType == \"Orb of Nonsense\"\n").is_err());
        assert!(check("Show\n    Class \"Helmet Thing\"\n").is_err());
        assert!(check("Show\n    PlayEffect Rainbow\n").is_err());
        assert!(check("Hide\n").is_err());
    }
}
