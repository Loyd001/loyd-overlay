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
/// "Erledigt ✓" (the player picked it in the game): no more reminders.
pub const DONE_KEY: &str = "loyd.poe2.filterDone";
/// The card's line "Loot-Filter noch nicht ausgewählt" (on unless "false").
pub const LINE_KEY: &str = "loyd.poe2.filterLine";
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

/// The filter's version: in its first line; a newer one is written by itself
/// (then "im Spiel einmal neu laden"). 2: nothing hidden any more (TEST-19:
/// a mana flask and a quest item had no label), a block for everything else.
pub const VERSION: u32 = 2;

/// Base names (or parts of them) that always show (GGG's own lists).
#[derive(serde::Deserialize, Default)]
struct Bases {
    flasks: Vec<String>,
    charms: Vec<String>,
    socketables: Vec<String>,
    keys: Vec<String>,
    waystones: Vec<String>,
}

fn bases() -> Bases {
    serde_json::from_str(include_str!("../../../../src/data/poe2/filter-bases.json")).unwrap_or_default()
}

/// The filter for a build that wants `want` (tags as builds.rs), named `build`.
pub fn text(want: &[String], build: Option<&str>) -> String {
    let b = bases();
    let mut f = String::new();
    let mut add = |s: &str| {
        f.push_str(s);
        f.push('\n');
    };
    let list = |v: &[String]| v.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(" ");
    add(&format!("{MARK} · Version {VERSION}"));
    add("# DE: Einfacher Filter fürs Leveln von loyd.gg. Hebt Währung, Uniques, Seltenes, Gemmen, Fläschchen und Stiefel hervor.");
    add("#     Versteckt nichts: Jedes Item bekommt ein lesbares Namensschild (letzter Block zeigt alles andere).");
    add("# EN: Simple leveling filter by loyd.gg. Highlights currency, uniques, rares, gems, flasks and boots.");
    add("#     Hides nothing: every item gets a readable label (the last block shows everything else).");
    add("# Geschrieben von der loyd.gg App – Änderungen hier werden beim nächsten Update/Build-Wechsel überschrieben.");
    if let Some(bn) = build {
        add(&format!("# Build: {bn}"));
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
    add("    SetBackgroundColor 0 30 40 230");
    add("    PlayAlertSound 4 150");
    add("    PlayEffect Cyan");
    add("    MinimapIcon 1 Cyan Triangle");
    add("");
    add("# Alle andere Währung / all other currency");
    add("Show");
    add("    Class \"Currency\"");
    add("    SetFontSize 38");
    add("    SetTextColor 255 207 132 255");
    add("    SetBorderColor 255 207 132 255");
    add("    SetBackgroundColor 0 0 0 230");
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
    add("# Lebens- und Manafläschchen (beim Leveln wichtig) / life and mana flasks");
    add("Show");
    add(&format!("    BaseType {}", list(&b.flasks)));
    add("    SetFontSize 36");
    add("    SetTextColor 255 255 255 255");
    add("    SetBorderColor 230 120 120 255");
    add("    SetBackgroundColor 25 0 0 230");
    add("");
    add("# Phiolen / charms");
    add("Show");
    add(&format!("    BaseType == {}", list(&b.charms)));
    add("    SetFontSize 36");
    add("    SetTextColor 255 255 255 255");
    add("    SetBorderColor 160 200 255 255");
    add("    SetBackgroundColor 0 0 0 230");
    add("");
    add("# Runen und Seelenkerne / runes and soul cores");
    add("Show");
    add(&format!("    BaseType {}", list(&b.socketables)));
    add("    SetFontSize 38");
    add("    SetTextColor 180 220 255 255");
    add("    SetBorderColor 180 220 255 255");
    add("    SetBackgroundColor 0 10 30 230");
    add("    MinimapIcon 2 Blue Triangle");
    add("");
    add("# Schlüssel, Fragmente, Tafeln / keys, fragments, tablets");
    add("Show");
    add(&format!("    BaseType {}", list(&b.keys)));
    add("    SetFontSize 38");
    add("    SetTextColor 230 180 255 255");
    add("    SetBorderColor 200 120 255 255");
    add("    SetBackgroundColor 20 0 30 230");
    add("    MinimapIcon 2 Purple Square");
    add("");
    add("# Wegsteine / waystones");
    add("Show");
    add(&format!("    BaseType {}", list(&b.waystones)));
    add("    SetFontSize 40");
    add("    SetTextColor 255 255 255 255");
    add("    SetBorderColor 255 255 255 255");
    add("    SetBackgroundColor 0 0 0 230");
    add("    MinimapIcon 2 White Square");
    add("");
    add("# Stiefel (Bewegungstempo!) / boots (movement speed!)");
    add("Show");
    add("    Class \"Boots\"");
    add("    Rarity Magic Rare");
    add("    SetFontSize 40");
    add("    SetBorderColor 0 200 120 255");
    add("    MinimapIcon 2 Green Kite");
    add("");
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
    add("# Danach: normale und magische Items etwas ruhiger, aber gut lesbar / after: plain items calmer, still readable");
    add("Show");
    add("    Rarity Normal Magic");
    add("    AreaLevel >= 15");
    add("    SetFontSize 30");
    add("    SetTextColor 210 210 210 255");
    add("    SetBackgroundColor 0 0 0 200");
    add("");
    add("# Alles andere (Quest-Gegenstände, Gold …) gut lesbar / everything else (quest items, gold …) readable");
    add("Show");
    add("    SetFontSize 34");
    add("    SetTextColor 255 255 255 255");
    add("    SetBackgroundColor 0 0 0 220");
    f
}

const COLOURS: [&str; 11] = ["Red", "Green", "Blue", "Brown", "White", "Yellow", "Cyan", "Grey", "Orange", "Pink", "Purple"];
const SHAPES: [&str; 12] = ["Circle", "Diamond", "Hexagon", "Square", "Star", "Triangle", "Cross", "Moon", "Raindrop", "Kite", "Pentagon", "UpsideDownHouse"];
const CLASSES: [&str; 2] = ["Currency", "Boots"];

/// The filter checked against GGG's filter reference (keywords, value
/// ranges) and the base names against the trade site's list: Err with the
/// line when anything would not load.
pub fn check(text: &str) -> Result<(), String> {
    let statics: serde_json::Value = serde_json::from_str(include_str!("../../../../src/data/poe2/trade-static.json")).map_err(|e| e.to_string())?;
    let b = bases();
    let ours: Vec<&String> = b.flasks.iter().chain(&b.charms).chain(&b.socketables).chain(&b.keys).chain(&b.waystones).collect();
    let known = |n: &str| n == "Uncut" || statics["en"].get(n).is_some() || ours.iter().any(|o| o.as_str() == n);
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
            // Never a tiny label (TEST-19): 30 and up.
            "SetFontSize" => ints(1).is_some_and(|v| (30..=45).contains(&v[0])),
            // Text never see-through.
            "SetTextColor" => (ints(3).or_else(|| ints(4))).is_some_and(|v| v.iter().all(|c| (0..=255).contains(c)) && v.get(3).is_none_or(|a| *a >= 200)),
            "SetBorderColor" | "SetBackgroundColor" => (ints(3).or_else(|| ints(4))).is_some_and(|v| v.iter().all(|c| (0..=255).contains(c))),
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
    // The last block shows everything else: a block with no condition.
    let last = text.rsplit("\nShow\n").next().unwrap_or("");
    if last.lines().any(|l| { let k = l.trim().split(' ').next().unwrap_or(""); ["Class", "BaseType", "Rarity", "AreaLevel", "ItemLevel", "BaseEnergyShield", "BaseArmour", "BaseEvasion"].contains(&k) }) {
        return Err("the last block must show everything else".into());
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

/// The version in an installed file's first line (0: before versions).
pub fn version_of(path: &Path) -> Option<u32> {
    let t = std::fs::read_to_string(path).ok()?;
    let first = t.lines().next()?;
    first.starts_with(MARK).then(|| first.rsplit("Version ").next().and_then(|v| v.trim().parse().ok()).unwrap_or(0))
}

/// The file in the folder: ours, and older than this app's filter.
pub fn outdated() -> bool {
    folder().and_then(|d| version_of(&d.join(FILE))).is_some_and(|v| v < VERSION)
}

/// Installed already (then a build change writes it again).
pub fn installed() -> bool {
    folder().is_some_and(|d| ours(&d.join(FILE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small stand-in for the game's matching: the first block whose
    /// conditions all fit the item. (class, base, rarity, area level, ES)
    fn first_block<'a>(text: &'a str, item: (&str, &str, &str, u32, u32)) -> Option<&'a str> {
        let (class, base, rarity, area, es) = item;
        let quoted = |s: &str| s.split('"').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
        let num = |s: &str, v: u32| {
            let mut w = s.split_whitespace();
            let (op, n) = (w.next().unwrap(), w.next().unwrap().parse::<u32>().unwrap());
            match op { "<" => v < n, "<=" => v <= n, ">" => v > n, ">=" => v >= n, _ => v == n }
        };
        text.split("
Show
").skip(1).find(|block| {
            block.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).all(|l| {
                let (k, rest) = l.split_once(' ').unwrap_or((l, ""));
                match k {
                    "Class" => quoted(rest).iter().any(|c| class.contains(c.as_str())),
                    "BaseType" if rest.starts_with("==") => quoted(rest).iter().any(|b| b == base),
                    "BaseType" => quoted(rest).iter().any(|b| base.contains(b.as_str())),
                    "Rarity" => rest.split_whitespace().any(|r| r == rarity),
                    "AreaLevel" => num(rest, area),
                    "BaseEnergyShield" => num(rest, es),
                    "BaseArmour" | "BaseEvasion" => num(rest, 0),
                    _ => true,
                }
            })
        })
    }

    #[test]
    fn the_filter_loads_and_hides_nothing() {
        let plain = text(&[], None);
        check(&plain).unwrap();
        let es = text(&["es".into(), "int".into(), "minion".into()], Some("Infernalistin"));
        check(&es).unwrap();
        assert!(es.starts_with(&format!("{MARK} · Version {VERSION}")));
        assert!(es.contains("BaseEnergyShield > 0") && !es.contains("BaseArmour"), "the build's defence only");
        assert!(!es.lines().any(|l| l.trim_start().starts_with("Hide")), "never hides");
        // TEST-19: every item ends in a Show block with a readable label.
        for item in [
            ("Mana Flasks", "Lesser Mana Flask", "Normal", 22, 0),
            ("Quest Items", "Proclamation of the Verdict", "Normal", 22, 0),
            ("Quest Items", "Some Story Item", "Quest", 30, 0),
            ("One Hand Maces", "Wooden Club", "Normal", 22, 0),
            ("Wands", "Withered Wand", "Magic", 40, 0),
            ("Stackable Currency", "Orb of Augmentation", "Normal", 22, 0),
            ("Stackable Currency", "Divine Orb", "Normal", 22, 0),
            ("Socketable", "Lesser Iron Rune", "Normal", 22, 0),
            ("Waystones", "Waystone (Tier 1)", "Normal", 65, 0),
            ("Body Armours", "Silk Robe", "Normal", 22, 20),
        ] {
            let block = first_block(&es, item).unwrap_or_else(|| panic!("{item:?}: no Show block"));
            let size: u32 = block.lines().find_map(|l| l.trim().strip_prefix("SetFontSize ")).map(|v| v.parse().unwrap()).unwrap_or(32);
            assert!(size >= 30, "{item:?}: readable ({size})");
        }
        assert!(first_block(&es, ("Mana Flasks", "Lesser Mana Flask", "Normal", 22, 0)).unwrap().contains("230 120 120"), "flasks have their own block");
        // Every base name (part) is one of GGG's.
        let known: serde_json::Value = serde_json::from_str(include_str!("../../../../src/data/poe2/filter-known.json")).unwrap();
        let names: Vec<&str> = known["names"].as_array().unwrap().iter().filter_map(|n| n.as_str()).collect();
        for l in es.lines().filter(|l| l.trim_start().starts_with("BaseType")) {
            for b in l.split('"').skip(1).step_by(2) {
                assert!(b == "Uncut" || names.iter().any(|n| n.contains(b)), "{b}: a real base");
            }
        }
        // The check finds what would not load or would hide.
        assert!(check("Show
    SetFontSize 99
").is_err());
        assert!(check("Show
    SetFontSize 24
").is_err(), "no tiny labels");
        assert!(check("Show
    SetTextColor 255 255 255 40
").is_err(), "no see-through text");
        assert!(check("Show
    BaseType == \"Orb of Nonsense\"
").is_err());
        assert!(check("Show
    Class \"Helmet Thing\"
").is_err());
        assert!(check("Show
    Rarity Rare
").is_err(), "the last block must show everything else");
        assert!(check("Hide
").is_err());
    }
}
