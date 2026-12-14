//! "loyd.gg Loot-Filter": our own loot filter for the campaign and the
//! endgame, written with the game's own item filter function (no other
//! filter copied, own sounds).
//!
//! - Three steps (Settings, the filter window): "Sanft" hides nothing,
//!   "Normal" (default) hides plain weapons and armour that do not fit the
//!   build from act 2 on, "Streng" more and earlier, later also rares that do
//!   not fit. It grows with the area level by itself (campaign → endgame).
//! - Hidden is only what is surely gear: weapons by their exact base names
//!   (GGG's list, by the kind word in the name) and armour by its own defence
//!   (BaseArmour / BaseEvasion / BaseEnergyShield > 0). Currency, gold,
//!   flasks of the right tier, quest items, gems, runes, keys, fragments,
//!   tablets, waystones, uniques and whatever fits the build always show;
//!   quest items have no known class name, so no hide rule can reach them.
//!   Alt shows hidden items anyway (the game's own function).
//! - Flasks: the tier right for the area level lights up ("Upgrade!"),
//!   old ones get small (Streng: hidden much later).
//! - Our own short sounds (made here, `loydgg-*.wav` beside the filter), as
//!   `CustomAlertSoundOptional`: without the file the game's own sound plays.
//!   Can be switched off ("Filter-Töne").
//! - Only our own files in Dokumente\My Games\Path of Exile 2. Written again
//!   on a build change, a new step and a new version: "im Spiel neu laden".
//! - Keywords from GGG's filter reference (pathofexile.com/item-filter/about);
//!   names from GGG's trade site data (filter-bases.json); `check` proves the
//!   file before it is written.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "loydgg-leveling.filter";
/// The first line: the file is ours (written again only then).
pub const MARK: &str = "# loyd.gg Leveling-Filter";
/// "Erledigt ✓" (the player picked it in the game): no more reminders.
pub const DONE_KEY: &str = "loyd.poe2.filterDone";
/// The card's line "Loot-Filter noch nicht ausgewählt" (on unless "false").
pub const LINE_KEY: &str = "loyd.poe2.filterLine";
/// 2.1.51b (TEST-51: the line stood on the card while the first start's questions were still open): the
/// line only once the questions and the hints are behind (`first_start_busy`), installed, not done, on.
pub fn line_due(installed: bool, done: bool, on: bool, first_start_busy: bool) -> bool {
    installed && !done && on && !first_start_busy
}

/// Settings → "Leveling-Filter installieren": its value changes with each press.
pub const INSTALL_KEY: &str = "loyd.poe2.filterInstall";
/// The step: "gentle", "normal" (default), "strict".
pub const TIER_KEY: &str = "loyd.poe2.filterTier";
/// Our sounds in the filter (on unless "false").
pub const SOUND_KEY: &str = "loyd.poe2.filterSounds";

/// 3: the three steps, flask upgrades, endgame, own sounds (2.1.29). 4: names 1.0 no longer has left out (2.1.45).
pub const VERSION: u32 = 4;

const TOP: [&str; 6] = ["Mirror of Kalandra", "Divine Orb", "Orb of Annulment", "Perfect Jeweller's Orb", "Perfect Exalted Orb", "Fracturing Orb"];
const GOOD: [&str; 12] = [
    "Exalted Orb", "Greater Exalted Orb", "Chaos Orb", "Greater Chaos Orb", "Regal Orb", "Greater Regal Orb",
    "Orb of Alchemy", "Vaal Orb", "Gemcutter's Prism", "Greater Jeweller's Orb", "Lesser Jeweller's Orb", "Orb of Chance",
];
/// Our sounds: file, notes (Hz, start s, length s).
pub const SOUNDS: [(&str, &[(f32, f32, f32)]); 4] = [
    ("loydgg-sehr-wertvoll.wav", &[(1046.5, 0.0, 0.5), (1318.5, 0.07, 0.5), (1568.0, 0.14, 0.55), (2093.0, 0.21, 0.7)]),
    ("loydgg-wertvoll.wav", &[(659.3, 0.0, 0.45), (987.8, 0.09, 0.55)]),
    ("loydgg-unique.wav", &[(392.0, 0.0, 0.6), (587.3, 0.1, 0.6), (784.0, 0.2, 0.75)]),
    ("loydgg-build.wav", &[(880.0, 0.0, 0.35), (1318.5, 0.08, 0.45)]),
];

/// Where PoE2 reads filters: Dokumente\My Games\Path of Exile 2.
pub fn folder() -> Option<PathBuf> {
    crate::loyd::documents_dir().map(|d| d.join("My Games").join("Path of Exile 2"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Gentle,
    Normal,
    Strict,
}

impl Tier {
    pub fn from(v: Option<&str>) -> Tier {
        match v {
            Some("gentle") => Tier::Gentle,
            Some("strict") => Tier::Strict,
            _ => Tier::Normal,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Tier::Gentle => "gentle",
            Tier::Normal => "normal",
            Tier::Strict => "strict",
        }
    }
}

/// What the filter is written for.
#[derive(Debug, Clone)]
pub struct Opts {
    pub tier: Tier,
    /// The build's tags (builds.rs `Values::want`): its defence.
    pub want: Vec<String>,
    /// The build's weapon kinds ("Wand", "Bow" …); empty: no build.
    pub weapons: Vec<String>,
    pub build: Option<String>,
    pub sounds: bool,
    /// 2.1.40: written for Path of Exile 2 1.0 (from the launch on): its base names.
    pub one_oh: bool,
    /// 2.1.40, plan B: the simple, safe variant (loyd.gg's switch, or the full one failed its check).
    pub simple: bool,
}

/// 2.1.40: base types 1.0 renamed (GGG's patch notes 1.0.0: "Renamed the Spear base type Sword
/// Spear to Bladed Spear"). From the launch the filter uses the new name; the check knows both.
pub const RENAMED_1_0: [(&str, &str); 1] = [("Sword Spear", "Bladed Spear")];
/// 2.1.45 (launch check): exact names our lists have that GGG's 1.0 item list (trade site data,
/// 11.12.2026 15:48, already 1.0: "Bladed Spear" there) no longer has – left out from the launch on,
/// so the game never finds a name it does not know. Only ever less shown or hidden, never more hidden.
pub const GONE_1_0: [&str; 15] = [
    "Kris Knife", "Wyrm Quarterstaff", "Corrupted Verisium", "Founders Verisium", "Mutated Verisium", "Starlit Ore",
    "Thaumaturgic Flux (Level 2)", "Thaumaturgic Flux (Level 3)", "Thaumaturgic Flux (Level 4)", "Thaumaturgic Flux (Level 5)",
    "Thaumaturgic Flux (Level 6)", "Thaumaturgic Flux (Level 7)", "Zarokh's Reliquary Key: Blessed Bonds",
    "Zarokh's Reliquary Key: Sandstorm Visage", "Zarokh's Reliquary Key: Sekhema's Resolve",
];

/// The line that says the file is written for 1.0 (written again at the first game start after it).
pub const ONE_OH_LINE: &str = "# Stand: Path of Exile 2 1.0";
/// The line of the simple variant (plan B).
pub const SIMPLE_LINE: &str = "# Einfache Variante / simple variant";

/// From the launch on (Fri 11.12.2026 19:00 UTC, `live::LAUNCH_AT`): Path of Exile 2 1.0.
pub fn one_oh_at(now: i64) -> bool {
    crate::loyd::live::LAUNCH_AT.is_some_and(|at| now >= at)
}

fn base_name(n: &str, one_oh: bool) -> String {
    match RENAMED_1_0.iter().find(|(old, _)| *old == n) {
        Some((_, new)) if one_oh => new.to_string(),
        _ => n.to_string(),
    }
}

/// Names and parts of names from GGG's lists.
#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Bases {
    flasks: Vec<String>,
    flask_tiers: Vec<(String, u32)>,
    charms: Vec<String>,
    socketables: Vec<String>,
    keys: Vec<String>,
    waystone_tiers: Vec<String>,
    omens: Vec<String>,
    catalysts: Vec<String>,
    essences: Vec<String>,
    endgame: Vec<String>,
    jewels: Vec<String>,
    weapon_kinds: Vec<String>,
    weapons: BTreeMap<String, Vec<String>>,
}

fn bases() -> Bases {
    serde_json::from_str(include_str!("../../../../src/data/poe2/filter-bases.json")).unwrap_or_default()
}

fn quoted(v: &[String]) -> String {
    v.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(" ")
}

/// The filter being written.
struct Out(String);

impl Out {
    fn block(&mut self, kind: &str, comment: &str, lines: &[String]) {
        self.0.push_str(&format!("# {comment}\n{kind}\n"));
        for l in lines {
            self.0.push_str(&format!("    {l}\n"));
        }
        self.0.push('\n');
    }
    fn show(&mut self, comment: &str, lines: &[String]) {
        self.block("Show", comment, lines);
    }
    fn hide(&mut self, comment: &str, lines: &[String]) {
        self.block("Hide", comment, lines);
    }
}

fn l(s: &str) -> String {
    s.to_string()
}

/// The filter for `o`.
pub fn text(o: &Opts) -> String {
    let b = bases();
    let mut f = Out(String::new());
    let snd = |file: &str, vol: u32, id: u32| -> Vec<String> {
        if o.sounds { vec![format!("PlayAlertSound {id} {vol}"), format!("CustomAlertSoundOptional \"{file}\" {vol}")] } else { vec![] }
    };
    let with = |mut v: Vec<String>, more: Vec<String>| {
        v.extend(more);
        v
    };
    let tier_name = match o.tier {
        Tier::Gentle => "Sanft / gentle",
        Tier::Normal => "Normal",
        Tier::Strict => "Streng / strict",
    };
    f.0.push_str(&format!("{MARK} · Version {VERSION}\n"));
    if o.one_oh {
        f.0.push_str(&format!("{ONE_OH_LINE}\n"));
    }
    f.0.push_str(&format!("# Stufe / step: {tier_name}{}\n", o.build.as_ref().map(|b| format!(" · Build: {b}")).unwrap_or_default()));
    f.0.push_str("# DE: Filter von loyd.gg für Kampagne und Endgame. Wächst mit der Gebietsstufe. Ausgeblendetes zeigt Alt trotzdem.\n");
    f.0.push_str("#     Immer sichtbar: Währung, Gold, Fläschchen, Quest-Gegenstände, Gemmen, Runen, Schlüssel, Wegsteine, Uniques.\n");
    f.0.push_str("# EN: loyd.gg filter for campaign and endgame. Grows with the area level. Alt still shows what is hidden.\n");
    f.0.push_str("#     Always shown: currency, gold, flasks, quest items, gems, runes, keys, waystones, uniques.\n");
    f.0.push_str("# Geschrieben von der loyd.gg App – wird bei Update, Stufen- oder Build-Wechsel neu geschrieben.\n\n");

    // ---- what always shows, strongest first
    f.show("Sehr wertvolle Währung / top currency", &with(vec![l("Class \"Currency\""), format!("BaseType == {}", quoted(&TOP.map(String::from))), l("SetFontSize 45"), l("SetTextColor 255 0 0 255"), l("SetBorderColor 255 0 0 255"), l("SetBackgroundColor 255 255 255 255"), l("PlayEffect Red"), l("MinimapIcon 0 Red Star")], snd(SOUNDS[0].0, 220, 6)));
    f.show("Wertvolle Währung / good currency", &with(vec![l("Class \"Currency\""), format!("BaseType == {}", quoted(&GOOD.map(String::from))), l("SetFontSize 42"), l("SetTextColor 255 255 255 255"), l("SetBorderColor 255 207 0 255"), l("SetBackgroundColor 120 60 0 240"), l("PlayEffect Yellow"), l("MinimapIcon 1 Yellow Circle")], snd(SOUNDS[1].0, 160, 2)));
    f.show("Ungeschnittene Gemmen / uncut gems", &with(vec![l("BaseType \"Uncut\""), l("SetFontSize 40"), l("SetTextColor 20 240 240 255"), l("SetBorderColor 20 240 240 255"), l("SetBackgroundColor 0 30 40 230"), l("PlayEffect Cyan"), l("MinimapIcon 1 Cyan Triangle")], snd(SOUNDS[3].0, 120, 4)));
    f.show("Omen / omens", &with(vec![format!("BaseType == {}", quoted(&b.omens)), l("SetFontSize 42"), l("SetTextColor 255 120 255 255"), l("SetBorderColor 255 120 255 255"), l("SetBackgroundColor 30 0 30 240"), l("PlayEffect Pink"), l("MinimapIcon 1 Pink Moon")], snd(SOUNDS[1].0, 150, 2)));
    f.show("Katalysatoren, Essenzen / catalysts, essences", &[format!("BaseType == {}", quoted(&[b.catalysts.clone(), b.essences.clone()].concat())), l("SetFontSize 40"), l("SetTextColor 255 170 90 255"), l("SetBorderColor 255 170 90 255"), l("SetBackgroundColor 25 10 0 230"), l("MinimapIcon 2 Orange Hexagon")]);
    let endgame: Vec<String> = b.endgame.iter().filter(|n| !(o.one_oh && GONE_1_0.contains(&n.as_str()))).cloned().collect();
    f.show("Endgame: Fragmente, Splitter, Delirium, Abyss, Expedition, Vaal / endgame items", &[format!("BaseType == {}", quoted(&endgame)), l("SetFontSize 40"), l("SetTextColor 230 180 255 255"), l("SetBorderColor 200 120 255 255"), l("SetBackgroundColor 20 0 30 235"), l("PlayEffect Purple Temp"), l("MinimapIcon 1 Purple Square")]);
    f.show("Alle andere Währung (nie versteckt) / all other currency (never hidden)", &[l("Class \"Currency\""), l("SetFontSize 38"), l("SetTextColor 255 207 132 255"), l("SetBorderColor 255 207 132 255"), l("SetBackgroundColor 0 0 0 230"), l("MinimapIcon 2 White Circle")]);
    f.show("Uniques", &with(vec![l("Rarity Unique"), l("SetFontSize 42"), l("SetTextColor 175 96 37 255"), l("SetBorderColor 175 96 37 255"), l("SetBackgroundColor 20 10 0 240"), l("PlayEffect Brown"), l("MinimapIcon 1 Brown Star")], snd(SOUNDS[2].0, 170, 3)));
    // Waystones: higher tiers louder.
    let w = &b.waystone_tiers;
    if w.len() >= 16 {
        f.show("Wegsteine Stufe 11–16 / waystones tier 11-16", &with(vec![format!("BaseType == {}", quoted(&w[10..16])), l("SetFontSize 45"), l("SetTextColor 255 255 255 255"), l("SetBorderColor 255 60 60 255"), l("SetBackgroundColor 60 0 0 240"), l("PlayEffect Red"), l("MinimapIcon 0 Red Square")], snd(SOUNDS[1].0, 150, 2)));
        f.show("Wegsteine Stufe 6–10 / waystones tier 6-10", &[format!("BaseType == {}", quoted(&w[5..10])), l("SetFontSize 42"), l("SetTextColor 255 255 255 255"), l("SetBorderColor 255 255 0 255"), l("SetBackgroundColor 0 0 0 240"), l("PlayEffect White"), l("MinimapIcon 1 White Square")]);
    }
    f.show("Wegsteine / waystones", &[l("BaseType \"Waystone\""), l("SetFontSize 40"), l("SetTextColor 255 255 255 255"), l("SetBorderColor 255 255 255 255"), l("SetBackgroundColor 0 0 0 230"), l("MinimapIcon 2 White Square")]);
    f.show("Juwelen / jewels", &[format!("BaseType == {}", quoted(&b.jewels)), l("SetFontSize 40"), l("SetTextColor 120 255 200 255"), l("SetBorderColor 120 255 200 255"), l("SetBackgroundColor 0 20 15 235"), l("MinimapIcon 2 Green Diamond")]);

    // ---- flasks: the tier right now lights up; old ones small (Streng: hidden much later)
    let t = &b.flask_tiers;
    let pair = |i: usize| vec![format!("{} Life Flask", t[i].0), format!("{} Mana Flask", t[i].0)];
    for i in 0..t.len() {
        let from = t[i].1.saturating_sub(3).max(1);
        let until = t.get(i + 1).map(|n| n.1 + 8);
        let mut up = vec![format!("BaseType == {}", quoted(&pair(i))), format!("AreaLevel >= {from}")];
        if let Some(u) = until {
            up.push(format!("AreaLevel < {u}"));
        }
        up.extend([l("SetFontSize 40"), l("SetTextColor 255 255 255 255"), l("SetBorderColor 90 255 120 255"), l("SetBackgroundColor 0 40 10 240"), l("PlayEffect Green Temp"), l("MinimapIcon 2 Green Raindrop")]);
        f.show(&format!("Fläschchen-Upgrade: {} (ab Gebietsstufe ~{}) / flask upgrade", t[i].0, t[i].1), &up);
        if let (Some(u), Some(after)) = (until, t.get(i + 2)) {
            if o.tier == Tier::Strict {
                f.hide(&format!("Streng: alte Fläschchen ({}) / strict: old flasks", t[i].0), &[format!("BaseType == {}", quoted(&pair(i))), format!("AreaLevel >= {}", after.1 + 15), l("SetFontSize 30")]);
            }
            if o.tier != Tier::Gentle {
                f.show(&format!("Alte Fläschchen ({}) kleiner / old flasks smaller", t[i].0), &[format!("BaseType == {}", quoted(&pair(i))), format!("AreaLevel >= {u}"), l("SetFontSize 30"), l("SetTextColor 200 200 200 255"), l("SetBackgroundColor 0 0 0 200")]);
            }
        }
    }
    f.show("Fläschchen (alle anderen) / flasks (all others)", &[format!("BaseType {}", quoted(&b.flasks)), l("SetFontSize 36"), l("SetTextColor 255 255 255 255"), l("SetBorderColor 230 120 120 255"), l("SetBackgroundColor 25 0 0 230")]);
    f.show("Phiolen / charms", &[format!("BaseType == {}", quoted(&b.charms)), l("SetFontSize 36"), l("SetTextColor 255 255 255 255"), l("SetBorderColor 160 200 255 255"), l("SetBackgroundColor 0 0 0 230")]);
    f.show("Runen und Seelenkerne / runes and soul cores", &[format!("BaseType {}", quoted(&b.socketables)), l("SetFontSize 38"), l("SetTextColor 180 220 255 255"), l("SetBorderColor 180 220 255 255"), l("SetBackgroundColor 0 10 30 230"), l("MinimapIcon 2 Blue Triangle")]);
    f.show("Schlüssel, Tafeln, Splitter / keys, tablets, splinters", &[format!("BaseType {}", quoted(&b.keys)), l("SetFontSize 38"), l("SetTextColor 230 180 255 255"), l("SetBorderColor 200 120 255 255"), l("SetBackgroundColor 20 0 30 230"), l("MinimapIcon 2 Purple Square")]);
    f.show("Stiefel (Bewegungstempo!) / boots (movement speed!)", &[l("Class \"Boots\""), l("Rarity Magic Rare"), l("SetFontSize 40"), l("SetBorderColor 0 200 120 255"), l("MinimapIcon 2 Green Kite")]);

    // ---- the build: its defence and its weapons in its own frame
    let defs = [("es", "BaseEnergyShield"), ("armour", "BaseArmour"), ("evasion", "BaseEvasion")];
    let wanted: Vec<&str> = defs.iter().filter(|(t, _)| o.want.iter().any(|w| w == t)).map(|(_, c)| *c).collect();
    let unwanted: Vec<&str> = if wanted.is_empty() { vec![] } else { defs.iter().filter(|(t, _)| !o.want.iter().any(|w| w == t)).map(|(_, c)| *c).collect() };
    // 2.1.40: from the launch on with the names 1.0 gives (Bladed Spear).
    let names_of = |kinds: &[String]| -> Vec<String> { kinds.iter().flat_map(|k| b.weapons.get(k).cloned().unwrap_or_default()).filter(|n| !(o.one_oh && GONE_1_0.contains(&n.as_str()))).map(|n| base_name(&n, o.one_oh)).collect() };
    let own_weapons = names_of(&o.weapons);
    let other_kinds: Vec<String> = if o.weapons.is_empty() { vec![] } else { b.weapon_kinds.iter().filter(|k| !o.weapons.contains(k)).cloned().collect() };
    let other_weapons = names_of(&other_kinds);
    let all_weapons = names_of(&b.weapon_kinds);
    let build_sound = snd(SOUNDS[3].0, 110, 1);
    for c in &wanted {
        f.show(&format!("Seltenes für deinen Build ({c}) / rares for your build"), &with(vec![l("Rarity Rare"), format!("{c} > 0"), l("SetFontSize 42"), l("SetTextColor 255 255 119 255"), l("SetBorderColor 94 231 255 255"), l("SetBackgroundColor 0 25 35 240"), l("MinimapIcon 1 Yellow Diamond")], build_sound.clone()));
    }
    if !own_weapons.is_empty() {
        f.show("Seltene Waffen für deinen Build / rare weapons for your build", &with(vec![l("Rarity Rare"), format!("BaseType == {}", quoted(&own_weapons)), l("SetFontSize 42"), l("SetTextColor 255 255 119 255"), l("SetBorderColor 94 231 255 255"), l("SetBackgroundColor 0 25 35 240"), l("MinimapIcon 1 Yellow Diamond")], build_sound.clone()));
    }
    // Streng, later: rares that do not fit go (accessories never: no defence, no weapon).
    if o.tier == Tier::Strict {
        if !other_weapons.is_empty() {
            f.hide("Streng: seltene Waffen, die nicht passen / strict: rare weapons that do not fit", &[l("Rarity Rare"), format!("BaseType == {}", quoted(&other_weapons)), l("AreaLevel >= 45"), l("SetFontSize 30")]);
        }
        for c in &unwanted {
            f.hide(&format!("Streng: seltene Rüstung ohne deine Verteidigung ({c}) / strict: rare armour not for you"), &[l("Rarity Rare"), format!("{c} > 0"), l("AreaLevel >= 45"), l("SetFontSize 30")]);
        }
    }
    f.show("Seltene Items / rares", &[l("Rarity Rare"), l("SetFontSize 38"), l("SetTextColor 255 255 119 255"), l("SetBorderColor 255 255 119 255"), l("MinimapIcon 2 Yellow Diamond")]);
    // Plain gear of the build: in the campaign always, in the endgame as crafting bases.
    for c in &wanted {
        f.show(&format!("Teile für deinen Build ({c}), Kampagne / pieces for your build, campaign"), &[l("Rarity Normal Magic"), format!("{c} > 0"), l("AreaLevel < 65"), l("SetFontSize 34"), l("SetBorderColor 94 231 255 200")]);
        f.show(&format!("Craft-Basen für deinen Build ({c}) / crafting bases for your build"), &[l("Rarity Normal Magic"), format!("{c} > 0"), l("ItemLevel >= 82"), l("SetFontSize 36"), l("SetBorderColor 94 231 255 255"), l("SetBackgroundColor 0 25 35 230")]);
    }
    if !own_weapons.is_empty() {
        f.show("Waffen für deinen Build, Kampagne / weapons for your build, campaign", &[l("Rarity Normal Magic"), format!("BaseType == {}", quoted(&own_weapons)), l("AreaLevel < 65"), l("SetFontSize 34"), l("SetBorderColor 94 231 255 200")]);
        f.show("Craft-Basen: Waffen für deinen Build / crafting bases: your weapons", &[l("Rarity Normal Magic"), format!("BaseType == {}", quoted(&own_weapons)), l("ItemLevel >= 82"), l("SetFontSize 36"), l("SetBorderColor 94 231 255 255"), l("SetBackgroundColor 0 25 35 230")]);
    }

    // ---- what goes (Normal / Streng), growing with the area level
    let hide_gear = |f: &mut Out, what: &str, rarity: &str, from: u32, weapons: &[String], defences: &[&str]| {
        if !weapons.is_empty() {
            f.hide(&format!("{what}: Waffen / weapons"), &[format!("Rarity {rarity}"), format!("BaseType == {}", quoted(weapons)), format!("AreaLevel >= {from}"), l("SetFontSize 30")]);
        }
        for c in defences {
            f.hide(&format!("{what}: Rüstung ({c}) / armour"), &[format!("Rarity {rarity}"), format!("{c} > 0"), format!("AreaLevel >= {from}"), l("SetFontSize 30")]);
        }
    };
    let every = ["BaseEnergyShield", "BaseArmour", "BaseEvasion"];
    match o.tier {
        Tier::Gentle => {}
        Tier::Normal => {
            if o.weapons.is_empty() && wanted.is_empty() {
                // No build: only plain white gear goes, from act 2 on.
                hide_gear(&mut f, "Normal ohne Build: weiße Ausrüstung ab Akt 2", "Normal", 25, &all_weapons, &every);
            } else {
                hide_gear(&mut f, "Normal: passt nicht zu deinem Build, ab Akt 2", "Normal Magic", 16, &other_weapons, &unwanted);
            }
            hide_gear(&mut f, "Normal, Endgame: weiße und magische Ausrüstung", "Normal Magic", 65, &all_weapons, &every);
        }
        Tier::Strict => {
            hide_gear(&mut f, "Streng: passt nicht zu deinem Build", "Normal Magic", 10, &other_weapons, &unwanted);
            hide_gear(&mut f, "Streng: weiße und magische Ausrüstung ab Akt 3", "Normal Magic", 30, &all_weapons, &every);
        }
    }

    // ---- everything else, readable (quest items, gold …): never hidden
    f.show("Ganz am Anfang: alles normal groß / at the very start: everything normal size", &[l("Rarity Normal Magic"), l("AreaLevel < 15"), l("SetFontSize 32")]);
    f.show("Danach: normale und magische Items ruhiger, gut lesbar / after: plain items calmer, readable", &[l("Rarity Normal Magic"), l("AreaLevel >= 15"), l("SetFontSize 30"), l("SetTextColor 210 210 210 255"), l("SetBackgroundColor 0 0 0 200")]);
    f.show("Alles andere (Quest-Gegenstände, Gold …) gut lesbar / everything else (quest items, gold …) readable", &[l("SetFontSize 34"), l("SetTextColor 255 255 255 255"), l("SetBackgroundColor 0 0 0 220")]);
    f.0
}

const COLOURS: [&str; 11] = ["Red", "Green", "Blue", "Brown", "White", "Yellow", "Cyan", "Grey", "Orange", "Pink", "Purple"];
const SHAPES: [&str; 12] = ["Circle", "Diamond", "Hexagon", "Square", "Star", "Triangle", "Cross", "Moon", "Raindrop", "Kite", "Pentagon", "UpsideDownHouse"];
const CLASSES: [&str; 2] = ["Currency", "Boots"];
const NUMERIC: [&str; 5] = ["AreaLevel", "ItemLevel", "BaseEnergyShield", "BaseArmour", "BaseEvasion"];

/// The filter checked against GGG's filter reference (keywords, value
/// ranges), the base names against GGG's lists, and our own rules: no tiny
/// or see-through labels, a Hide block only for surely-gear (exact weapon
/// or flask names or an armour's own defence, never uniques, never a class),
/// and a last block that shows everything else.
pub fn check(text: &str) -> Result<(), String> {
    let statics: serde_json::Value = serde_json::from_str(include_str!("../../../../src/data/poe2/trade-static.json")).map_err(|e| e.to_string())?;
    let b = bases();
    // 2.1.40: the names 1.0 gave are known too (before and after the launch).
    let renamed: Vec<String> = RENAMED_1_0.iter().map(|(_, new)| new.to_string()).collect();
    let weapons: Vec<&String> = b.weapons.values().flatten().chain(renamed.iter()).collect();
    let flask_names: Vec<String> = b.flask_tiers.iter().flat_map(|(t, _)| [format!("{t} Life Flask"), format!("{t} Mana Flask")]).collect();
    let lists: Vec<&String> = b.flasks.iter().chain(&b.charms).chain(&b.socketables).chain(&b.keys).chain(&b.waystone_tiers).chain(&b.omens).chain(&b.catalysts).chain(&b.essences).chain(&b.endgame).chain(&b.jewels).chain(weapons.iter().copied()).chain(&flask_names).collect();
    let known = |n: &str| n == "Uncut" || n == "Waystone" || renamed.iter().any(|r| r == n) || statics["en"].get(n).is_some() || lists.iter().any(|o| o.as_str() == n);
    let mut blocks: Vec<(String, Vec<String>)> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        let err = |m: &str| Err(format!("line {}: {m}: {raw}", i + 1));
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "Show" || line == "Hide" {
            blocks.push((line.to_string(), Vec::new()));
            continue;
        }
        let Some(block) = blocks.last_mut() else { return err("outside a block") };
        block.1.push(line.to_string());
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        let ints = |n: usize| -> Option<Vec<i64>> {
            let v: Vec<i64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            (v.len() == n && rest.split_whitespace().count() == n).then_some(v)
        };
        let quoted_vals = |s: &str| -> Option<Vec<String>> {
            let parts: Vec<&str> = s.split('"').collect();
            (parts.len() >= 3 && parts.len() % 2 == 1 && parts.iter().step_by(2).all(|p| p.trim().is_empty()))
                .then(|| parts.iter().skip(1).step_by(2).map(|p| p.to_string()).collect())
        };
        let compare = |s: &str| -> bool {
            let mut w = s.split_whitespace();
            matches!((w.next(), w.next(), w.next()), (Some(op), Some(n), None) if ["<", "<=", ">", ">=", "=", "=="].contains(&op) && n.parse::<u32>().is_ok())
        };
        let ok = match key {
            "Class" => quoted_vals(rest).is_some_and(|v| v.iter().all(|c| CLASSES.contains(&c.as_str()))),
            "BaseType" => quoted_vals(rest.trim_start_matches("==").trim()).is_some_and(|v| v.iter().all(|n| known(n))),
            "Rarity" => !rest.is_empty() && rest.split_whitespace().all(|r| ["Normal", "Magic", "Rare", "Unique"].contains(&r)),
            k if NUMERIC.contains(&k) => compare(rest),
            // Never a tiny label (TEST-19): 30 and up; text never see-through.
            "SetFontSize" => ints(1).is_some_and(|v| (30..=45).contains(&v[0])),
            "SetTextColor" => (ints(3).or_else(|| ints(4))).is_some_and(|v| v.iter().all(|c| (0..=255).contains(c)) && v.get(3).is_none_or(|a| *a >= 200)),
            "SetBorderColor" | "SetBackgroundColor" => (ints(3).or_else(|| ints(4))).is_some_and(|v| v.iter().all(|c| (0..=255).contains(c))),
            "PlayAlertSound" => ints(2).is_some_and(|v| (1..=16).contains(&v[0]) && (0..=300).contains(&v[1])),
            "CustomAlertSoundOptional" => {
                let parts: Vec<&str> = rest.split('"').collect();
                parts.len() == 3 && parts[1].starts_with("loydgg-") && parts[1].ends_with(".wav") && parts[2].trim().parse::<u32>().is_ok_and(|v| v <= 300)
            }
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
    // Hide only what is surely gear (or a flask by its exact name).
    for (_, lines) in blocks.iter().filter(|(k, _)| k == "Hide") {
        let has = |k: &str| lines.iter().any(|l| l.starts_with(k));
        let bases_ok = lines.iter().filter(|l| l.starts_with("BaseType")).all(|l| {
            l.starts_with("BaseType ==") && l.split('"').skip(1).step_by(2).all(|n| weapons.iter().any(|w| w.as_str() == n) || flask_names.iter().any(|f| f == n))
        });
        let flask = lines.iter().any(|l| l.starts_with("BaseType ==") && l.contains("Flask"));
        let rarity_ok = lines.iter().find(|l| l.starts_with("Rarity")).is_some_and(|r| !r.contains("Unique"));
        let defence = ["BaseEnergyShield >", "BaseArmour >", "BaseEvasion >"].iter().any(|d| has(d));
        let gear = rarity_ok && (has("BaseType") || defence);
        if has("Class") || !bases_ok || !(gear || flask) {
            return Err(format!("a Hide block that could reach more than gear: {lines:?}"));
        }
    }
    // The last block shows everything else: a Show with no condition.
    match blocks.last() {
        Some((k, lines)) if k == "Show" && !lines.iter().any(|l| ["Class", "BaseType", "Rarity"].iter().chain(NUMERIC.iter()).any(|c| l.starts_with(c))) => Ok(()),
        _ => Err("the last block must show everything else".into()),
    }
}

/// A short sound: notes with a soft start and a long fade (16-bit mono WAV).
pub fn wav(notes: &[(f32, f32, f32)]) -> Vec<u8> {
    const RATE: u32 = 22_050;
    let len = notes.iter().map(|(_, s, d)| s + d).fold(0.0f32, f32::max) + 0.05;
    let n = (len * RATE as f32) as usize;
    let mut buf = vec![0f32; n];
    for (freq, start, dur) in notes {
        let s0 = (start * RATE as f32) as usize;
        let count = (dur * RATE as f32) as usize;
        for i in 0..count.min(n.saturating_sub(s0)) {
            let t = i as f32 / RATE as f32;
            let attack = (t / 0.01).min(1.0);
            let env = attack * (-t * 5.5).exp();
            let v = (2.0 * std::f32::consts::PI * freq * t).sin() * 0.7 + (4.0 * std::f32::consts::PI * freq * t).sin() * 0.15;
            buf[s0 + i] += v * env * 0.22;
        }
    }
    let mut out = Vec::with_capacity(44 + n * 2);
    let data = (n * 2) as u32;
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for v in buf {
        out.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
    }
    out
}

/// Ours (written by the app): its first line.
pub fn ours(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t.starts_with(MARK))
}

/// 2.1.40, plan B: a simple, safe filter – nothing hidden, no exact base names; valuable
/// currency, uniques, rares and uncut gems stand out, everything else readable.
pub fn simple_text(o: &Opts) -> String {
    let mut f = Out(String::new());
    let snd = |file: &str, vol: u32, id: u32| -> Vec<String> {
        if o.sounds { vec![format!("PlayAlertSound {id} {vol}"), format!("CustomAlertSoundOptional \"{file}\" {vol}")] } else { vec![] }
    };
    let lines = |mut v: Vec<String>, more: Vec<String>| {
        v.extend(more);
        v
    };
    f.0.push_str(&format!("{MARK} · Version {VERSION}\n"));
    if o.one_oh {
        f.0.push_str(&format!("{ONE_OH_LINE}\n"));
    }
    f.0.push_str(&format!("{SIMPLE_LINE}\n"));
    f.0.push_str("# DE: Einfacher loyd.gg-Filter: blendet nichts aus, hebt Währung, Uniques, Seltenes und ungeschnittene Gemmen hervor.\n");
    f.0.push_str("# EN: Simple loyd.gg filter: hides nothing, highlights currency, uniques, rares and uncut gems.\n\n");
    f.show("Einzigartige Items / uniques", &lines(vec![l("Rarity Unique"), l("SetFontSize 42"), l("SetTextColor 175 96 37 255"), l("SetBorderColor 175 96 37 255"), l("SetBackgroundColor 20 10 0 240"), l("PlayEffect Brown"), l("MinimapIcon 1 Brown Star")], snd(SOUNDS[2].0, 160, 3)));
    f.show("Währung / currency", &lines(vec![l("Class \"Currency\""), l("SetFontSize 40"), l("SetTextColor 255 207 0 255"), l("SetBorderColor 255 207 0 255"), l("SetBackgroundColor 40 20 0 230"), l("MinimapIcon 2 Yellow Circle")], vec![]));
    f.show("Ungeschnittene Gemmen / uncut gems", &lines(vec![l("BaseType \"Uncut\""), l("SetFontSize 40"), l("SetTextColor 20 240 240 255"), l("SetBorderColor 20 240 240 255"), l("SetBackgroundColor 0 30 40 230"), l("PlayEffect Cyan"), l("MinimapIcon 1 Cyan Triangle")], vec![]));
    f.show("Seltene Items / rares", &[l("Rarity Rare"), l("SetFontSize 38"), l("SetTextColor 255 255 119 255"), l("SetBorderColor 255 255 119 255"), l("MinimapIcon 2 Yellow Diamond")]);
    f.show("Alles andere gut lesbar / everything else readable", &[l("SetFontSize 34"), l("SetTextColor 255 255 255 255"), l("SetBackgroundColor 0 0 0 220")]);
    f.0
}

/// Install (or write again) our file and our sounds; only ever our own files. 2.1.40, plan B: the
/// simple variant when loyd.gg asks for it (`o.simple`) or the full one fails its check – then
/// the file and whether it is the simple one, never an error for that.
pub fn write(o: &Opts) -> Result<(PathBuf, bool), String> {
    let full = text(o);
    let (text, simple) = match (o.simple, check(&full)) {
        (false, Ok(())) => (full, false),
        (_, r) => {
            if let Err(e) = r {
                crate::loyd::diag::line(&format!("poe2 filter: the full one failed its check ({e}) – the simple one"));
            }
            (simple_text(o), true)
        }
    };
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
    if o.sounds {
        for (file, notes) in SOUNDS {
            let p = dir.join(file);
            let bytes = wav(notes);
            if std::fs::read(&p).ok().as_deref() != Some(bytes.as_slice()) {
                let _ = crate::atomic_file::write(&p, &bytes);
            }
        }
    }
    Ok((path, simple))
}

/// The version in an installed file's first line (0: before versions).
pub fn version_of(path: &Path) -> Option<u32> {
    let t = std::fs::read_to_string(path).ok()?;
    let first = t.lines().next()?;
    first.starts_with(MARK).then(|| first.rsplit("Version ").next().and_then(|v| v.trim().parse().ok()).unwrap_or(0))
}

/// The file in the folder: ours, and older than this app's filter – 2.1.40: or written before
/// 1.0 while 1.0 is out, or the simple variant when it is not (or no longer) asked for.
pub fn outdated() -> bool {
    let Some(path) = folder().map(|d| d.join(FILE)) else { return false };
    let Some(v) = version_of(&path) else { return false };
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    outdated_text(v, &text, crate::clock::now_ms(), crate::loyd::remote::filter_simple())
}

fn outdated_text(v: u32, text: &str, now: i64, simple: bool) -> bool {
    let has = |line: &str| text.lines().any(|l| l.trim() == line);
    v < VERSION || (one_oh_at(now) && !has(ONE_OH_LINE)) || has(SIMPLE_LINE) != simple
}

/// Installed already (then a build change writes it again).
pub fn installed() -> bool {
    folder().is_some_and(|d| ours(&d.join(FILE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.1.51b (TEST-51): the card's filter line waits for the first start's questions and hints.
    #[test]
    fn the_filter_line_waits_for_the_first_start() {
        assert!(!line_due(true, false, true, true), "questions or hints open: not yet");
        assert!(line_due(true, false, true, false), "behind: now");
        assert!(!line_due(true, true, true, false) && !line_due(true, false, false, false) && !line_due(false, false, true, false));
        let src = include_str!("mod.rs");
        assert!(src.contains("self.on(filter::LINE_KEY), setup_open()),"), "the card asks with the first start's state");
    }

    /// One sample item: class, base, rarity, area level, item level, ES, armour, evasion.
    type Item<'a> = (&'a str, &'a str, &'a str, u32, u32, u32, u32, u32);

    /// A stand-in for the game's matching: the first block whose conditions
    /// all fit the item; "Show"/"Hide" and the block.
    fn first_block<'a>(text: &'a str, it: Item) -> Option<(&'a str, &'a str)> {
        let (class, base, rarity, area, ilvl, es, ar, ev) = it;
        let quoted = |s: &str| s.split('"').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
        let num = |s: &str, v: u32| {
            let mut w = s.split_whitespace();
            let (op, n) = (w.next().unwrap(), w.next().unwrap().parse::<u32>().unwrap());
            match op { "<" => v < n, "<=" => v <= n, ">" => v > n, ">=" => v >= n, _ => v == n }
        };
        let mut blocks = Vec::new();
        let mut kind: Option<&str> = None;
        let mut start = 0;
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let t = line.trim();
            if t == "Show" || t == "Hide" {
                if let Some(k) = kind {
                    blocks.push((k, &text[start..at]));
                }
                kind = Some(if t == "Show" { "Show" } else { "Hide" });
                start = at + line.len();
            }
            at += line.len();
        }
        if let Some(k) = kind {
            blocks.push((k, &text[start..]));
        }
        blocks.into_iter().find(|(_, block)| {
            block.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).all(|l| {
                let (k, r) = l.split_once(' ').unwrap_or((l, ""));
                match k {
                    "Class" => quoted(r).iter().any(|c| class.contains(c.as_str())),
                    "BaseType" if r.starts_with("==") => quoted(r).iter().any(|b| b == base),
                    "BaseType" => quoted(r).iter().any(|b| base.contains(b.as_str())),
                    "Rarity" => r.split_whitespace().any(|x| x == rarity),
                    "AreaLevel" => num(r, area),
                    "ItemLevel" => num(r, ilvl),
                    "BaseEnergyShield" => num(r, es),
                    "BaseArmour" => num(r, ar),
                    "BaseEvasion" => num(r, ev),
                    _ => true,
                }
            })
        })
    }

    fn opts(tier: Tier, build: bool) -> Opts {
        Opts {
            tier,
            want: if build { vec!["es".into(), "int".into(), "minion".into()] } else { vec![] },
            weapons: if build { vec!["Sceptre".into(), "Wand".into(), "Staff".into()] } else { vec![] },
            build: build.then(|| "Infernalistin".into()),
            sounds: true,
            one_oh: false,
            simple: false,
        }
    }

    #[test]
    fn every_step_loads_and_never_hides_what_matters() {
        let always: [Item; 9] = [
            ("Quest Items", "Proclamation of the Verdict", "Normal", 30, 30, 0, 0, 0),
            ("Quest Items", "Some Story Item", "Quest", 70, 70, 0, 0, 0),
            ("Mana Flasks", "Lesser Mana Flask", "Normal", 22, 22, 0, 0, 0),
            ("Life Flasks", "Grand Life Flask", "Magic", 33, 33, 0, 0, 0),
            ("Stackable Currency", "Gold", "Normal", 70, 70, 0, 0, 0),
            ("Waystones", "Waystone (Tier 12)", "Normal", 75, 75, 0, 0, 0),
            ("Stackable Currency", "Divine Orb", "Normal", 75, 75, 0, 0, 0),
            ("Socketable", "Lesser Iron Rune", "Normal", 40, 40, 0, 0, 0),
            ("Body Armours", "Silk Robe", "Normal", 40, 40, 30, 0, 0),
        ];
        for tier in [Tier::Gentle, Tier::Normal, Tier::Strict] {
            for build in [true, false] {
                let t = text(&opts(tier, build));
                check(&t).unwrap_or_else(|e| panic!("{tier:?} {build}: {e}"));
                for it in always {
                    // The ES robe only counts for the ES build.
                    if it.1 == "Silk Robe" && !build {
                        continue;
                    }
                    let (kind, block) = first_block(&t, it).unwrap_or_else(|| panic!("{tier:?}: {it:?} matched nothing"));
                    assert_eq!(kind, "Show", "{tier:?} build={build}: {it:?} hidden by {block}");
                    let size: u32 = block.lines().find_map(|l| l.trim().strip_prefix("SetFontSize ")).map(|v| v.parse().unwrap()).unwrap_or(32);
                    assert!(size >= 30, "{it:?}: readable");
                }
            }
        }
        // 2.1.45 (launch check): what 1.0 brings and the filter cannot know yet – new sword, dagger and
        // trap bases (Duelist, Shadow), new uniques, the league's new currency and new item classes –
        // is never hidden, in no step, with and without a build, early and late.
        let new_1_0: [Item; 9] = [
            ("One Hand Swords", "Duelling Sabre", "Normal", 30, 30, 0, 0, 0),
            ("Two Hand Swords", "Arena Greatsword", "Rare", 70, 70, 0, 0, 0),
            ("Daggers", "Shadow Dagger", "Normal", 30, 30, 0, 0, 0),
            ("Traps", "Cluster Trap", "Magic", 30, 30, 0, 0, 0),
            ("Body Armours", "Knight Armour", "Unique", 70, 70, 0, 300, 0),
            ("Stackable Currency", "Reforging Shard", "Normal", 70, 70, 0, 0, 0),
            ("Conqueror Supplies", "Supply Cache", "Normal", 20, 20, 0, 0, 0),
            ("Omen", "Omen of Unknown", "Normal", 70, 70, 0, 0, 0),
            ("Jewels", "Time-Lost Ruby", "Rare", 70, 70, 0, 0, 0),
        ];
        for tier in [Tier::Gentle, Tier::Normal, Tier::Strict] {
            for build in [true, false] {
                let t = text(&opts(tier, build));
                for it in new_1_0 {
                    if let Some((kind, block)) = first_block(&t, it) {
                        assert_eq!(kind, "Show", "{tier:?} build={build}: a new 1.0 item {it:?} hidden by {block}");
                    }
                }
            }
        }
        // Normal with the build: a club (not its weapon) goes from act 2, a wand stays.
        let n = text(&opts(Tier::Normal, true));
        assert_eq!(first_block(&n, ("One Hand Maces", "Wooden Club", "Normal", 20, 20, 0, 0, 0)).unwrap().0, "Hide", "a club for an ES caster");
        assert_eq!(first_block(&n, ("One Hand Maces", "Wooden Club", "Normal", 12, 12, 0, 0, 0)).unwrap().0, "Show", "early: still shown");
        assert_eq!(first_block(&n, ("Wands", "Withered Wand", "Magic", 20, 20, 0, 0, 0)).unwrap().0, "Show", "its own weapon");
        assert_eq!(first_block(&n, ("Body Armours", "Leather Vest", "Normal", 20, 20, 0, 0, 40)).unwrap().0, "Hide", "evasion armour for an ES build");
        // Gentle hides nothing at all.
        assert!(!text(&opts(Tier::Gentle, true)).lines().any(|l| l == "Hide"));
        // Strict: a rare evasion vest late goes, a rare ring stays.
        let s = text(&opts(Tier::Strict, true));
        assert_eq!(first_block(&s, ("Body Armours", "Leather Vest", "Rare", 50, 50, 0, 0, 40)).unwrap().0, "Hide");
        assert_eq!(first_block(&s, ("Rings", "Gold Ring", "Rare", 50, 50, 0, 0, 0)).unwrap().0, "Show");
        // Flask upgrade look at the right level.
        assert!(first_block(&n, ("Life Flasks", "Grand Life Flask", "Normal", 31, 31, 0, 0, 0)).unwrap().1.contains("90 255 120"));
        // Every name is one of GGG's.
        let known: serde_json::Value = serde_json::from_str(include_str!("../../../../src/data/poe2/filter-known.json")).unwrap();
        let names: Vec<&str> = known["names"].as_array().unwrap().iter().filter_map(|n| n.as_str()).collect();
        for l in s.lines().chain(n.lines()).filter(|l| l.trim_start().starts_with("BaseType")) {
            for b in l.split('"').skip(1).step_by(2) {
                assert!(b == "Uncut" || names.iter().any(|x| x.contains(b)), "{b}: a real base");
            }
        }
        // The check stops what would not load, hide too much or be unreadable.
        assert!(check("Show\n    SetFontSize 24\n").is_err(), "no tiny labels");
        assert!(check("Show\n    SetTextColor 255 255 255 40\n").is_err());
        assert!(check("Hide\n    Rarity Normal\n    AreaLevel >= 10\nShow\n").is_err(), "a hide that reaches quest items");
        assert!(check("Hide\n    Class \"Currency\"\nShow\n").is_err());
        assert!(check("Hide\n    Rarity Unique\n    BaseArmour > 0\nShow\n").is_err(), "never uniques");
        assert!(check("Show\n    Rarity Rare\n").is_err(), "the last block shows everything else");
        assert!(check("Show\n    BaseType == \"Orb of Nonsense\"\nShow\n").is_err());
    }

    #[test]
    fn own_sounds_are_short_and_soft() {
        for (file, notes) in SOUNDS {
            let w = wav(notes);
            assert!(w.starts_with(b"RIFF") && &w[8..12] == b"WAVE", "{file}");
            assert!(w.len() < 60_000, "{file}: short");
            let peak = w[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap();
            assert!(peak < 24_000, "{file}: not too loud ({peak})");
        }
        let off = text(&Opts { sounds: false, ..opts(Tier::Normal, true) });
        assert!(!off.contains("PlayAlertSound") && !off.contains("CustomAlertSound"), "Filter-Töne aus");
    }

    /// 2.1.40 (PoE2 1.0, "Sword Spear" renamed "Bladed Spear"): before the launch the old name, from
    /// it the new one; the check knows both; a file from before 1.0 is written again once 1.0 is
    /// out. Plan B: the simple variant passes the check, hides nothing, shows what matters.
    #[test]
    fn one_point_oh_names_and_plan_b() {
        let spear = Opts { weapons: vec!["Spear".into()], ..opts(Tier::Strict, true) };
        let before = text(&spear);
        let after = text(&Opts { one_oh: true, ..spear.clone() });
        assert!(before.contains("\"Sword Spear\"") && !before.contains("Bladed Spear") && !before.contains(ONE_OH_LINE));
        assert!(after.contains("\"Bladed Spear\"") && !after.contains("\"Sword Spear\"") && after.contains(ONE_OH_LINE));
        // 2.1.45: names 1.0 no longer has are left out from the launch on (GGG's 1.0 item list).
        let all = Opts { weapons: vec!["Knife".into(), "Quarterstaff".into(), "Spear".into()], ..opts(Tier::Strict, true) };
        let (b0, a0) = (text(&all), text(&Opts { one_oh: true, ..all.clone() }));
        for gone in ["Kris Knife", "Corrupted Verisium", "Thaumaturgic Flux (Level 7)"] {
            assert!(!a0.contains(&format!("\"{gone}\"")), "{gone} left out for 1.0");
        }
        assert!(b0.contains("\"Corrupted Verisium\""), "before the launch: as it was");
        assert!(VERSION >= 4, "a filter written by 2.1.44 at the launch is written again");
        check(&before).unwrap();
        check(&after).unwrap();
        // Every step, with and without a build, also for 1.0.
        for tier in [Tier::Gentle, Tier::Normal, Tier::Strict] {
            for build in [false, true] {
                check(&text(&Opts { one_oh: true, ..opts(tier, build) })).unwrap();
            }
        }
        let launch = crate::loyd::live::LAUNCH_AT.unwrap();
        assert!(!outdated_text(VERSION, &before, launch - 1, false), "before the launch: fine");
        assert!(outdated_text(VERSION, &before, launch, false), "1.0 is out: written again");
        assert!(!outdated_text(VERSION, &after, launch, false));
        // Plan B.
        let simple = simple_text(&Opts { one_oh: true, ..opts(Tier::Strict, true) });
        check(&simple).unwrap();
        assert!(simple.contains(SIMPLE_LINE) && !simple.lines().any(|l| l.trim() == "Hide") && !simple.contains("BaseType =="), "{simple}");
        for it in [("Currency", "Divine Orb", "Normal", 70, 70, 0, 0, 0), ("Body Armours", "Silk Robe", "Normal", 70, 70, 30, 0, 0), ("Spears", "Bladed Spear", "Normal", 70, 70, 0, 0, 0)] {
            assert_eq!(first_block(&simple, it).map(|b| b.0), Some("Show"), "{it:?}");
        }
        assert!(outdated_text(VERSION, &simple, launch, false), "simple, not asked for: the full one again");
        assert!(!outdated_text(VERSION, &simple, launch, true));
        assert!(outdated_text(VERSION, &after, launch, true), "loyd.gg asks for the simple one");
        let panel = include_str!("../panel.html");
        assert_eq!(panel.matches("fSimple: \"").count(), 3, "the note DE/EN/FR");
    }
}
