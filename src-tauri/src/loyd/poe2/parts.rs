//! 2.1.37 Baukasten: the card's parts as small windows of their own, like a
//! quest log – each on or off, each moved where you like (kept), see-through
//! by its own slider. A small loyd.gg knob is the mini mode: a click folds all
//! in or out, a right click (or its cog) opens the menu (presets "Einfach",
//! "Profi", "Alles in einer Karte" – the card as before –, the switches,
//! "Fixieren", "Anordnung zurücksetzen").
//!
//! Every part window is built like the card (no frame, see-through, on top,
//! no taskbar, never focused when shown) and takes the mouse only over its
//! own content (`hover` in mod.rs, the same watcher as the card): clicks and
//! the mouse wheel elsewhere go to the game; the keyboard goes back to the
//! game once the mouse leaves our windows; F7 hides them all; Alt-Tab away
//! hides them, back to PoE2 shows them.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{places, Poe2, read_json};

/// The parts that can be windows of their own, in their menu's order.
/// Umbau: "notes" – the notes and tips (Twitch Drops, update, live, tips) as an overlay of their own.
/// Umbau 2, Teil C: "xp" (the XP light), "cheat" (Spickzettel), "watch" (Stoppuhr) – at the end (the keys keep their index).
/// Umbau 3 (Loyd, 19.12.: „ein Overlay = eine Aufgabe“): "gems" – the gems out of „Dein Build“, an overlay of its own.
/// Umbau 4 (Loyd, 19.12., nachts: alle 6 Teilungen): "plan" (Build-Plan), "miss" (Nicht verpassen), "egplan" (Endgame-Plan –
/// "endgame" ist jetzt der Karten-Tracker), "lex" (Lexikon), "race" (Rennen gegen Loyd).
pub const PARTS: [&str; 20] = ["info", "quest", "boss", "build", "times", "map", "keys", "gear", "endgame", "bar", "notes", "xp", "cheat", "watch", "gems", "plan", "miss", "egplan", "lex", "race"];
/// Umbau 3/4 (Loyd: „niemand verliert etwas“): a part that came out of another one follows it until switched by hand.
pub const FOLLOWS: [(&str, &str); 6] = [("gems", "build"), ("plan", "build"), ("miss", "quest"), ("egplan", "endgame"), ("lex", "bar"), ("race", "times")];
/// Umbau 4: the ready sets (Alt+E panel and the main window) – one click switches the overlays, places and sizes stay.
/// „Einsteiger“ is also what a new install starts with.
/// Loyd (20.12.): the boss with it – it shows only in boss areas and helps beginners most.
pub const SET_BEGINNER: [&str; 6] = ["quest", "boss", "build", "gems", "xp", ITEM];
pub const SET_STANDARD: [&str; 13] = ["info", "quest", "miss", "boss", "build", "gems", "map", "times", "endgame", "egplan", "xp", "bar", ITEM];
pub const SETS: [&str; 3] = ["beginner", "standard", "all"];

/// The overlays of a set (`SETS`); none for an unknown name.
pub fn set_parts(name: &str) -> Option<Vec<&'static str>> {
    match name {
        "beginner" => Some(SET_BEGINNER.to_vec()),
        "standard" => Some(SET_STANDARD.to_vec()),
        "all" => Some(PARTS.iter().copied().chain([ITEM]).collect()),
        _ => None,
    }
}
/// Switched in the same menu, but no window of its own: the item window (it
/// comes only after Strg+C, as before).
pub const ITEM: &str = "item";
pub const KNOB: &str = "knob";
pub const PRESETS: [&str; 3] = ["simple", "pro", "card"];
pub const FILE: &str = "poe2-layout.json";
/// Well readable, not too see-through (the slider goes 40–100 %).
pub const DEFAULT_OPACITY: u8 = 92;
/// A part window's width at scale 1 (logical px). 2.1.37b: narrower than the
/// card (326) – three columns fit beside the game's controls on Full HD (TEST-29).
pub const WIDTH: f64 = 290.0;
const KNOB_SIZE: f64 = 64.0;

/// The knob's size (logical px at zoom 1).
pub fn knob_size() -> f64 {
    KNOB_SIZE
}

/// What is on in each preset ("card": the one card, no part windows).
pub fn preset_parts(preset: &str) -> &'static [&'static str] {
    match preset {
        "simple" => &["info", "quest", "boss", "xp", ITEM],
        // 2.1.38: Profi shows every Profi window at once, the area guide ("map") included.
        // "Meine Ausrüstung" stays by its own switch: an eleventh window lay over the
        // life orb on a 1440p screen (the real-window check).
        "pro" => &["info", "quest", "boss", "build", "times", "map", "keys", "endgame", "bar", "notes", "xp", ITEM],
        _ => &[ITEM],
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    /// "simple", "pro" or "card".
    pub preset: String,
    /// The player's own switches, over the preset's (cleared on a new preset).
    pub on: BTreeMap<String, bool>,
    /// Where each window was moved to (physical px, its top left).
    pub places: BTreeMap<String, (i32, i32)>,
    pub opacity: BTreeMap<String, u8>,
    /// "Fixieren": nothing moves by accident.
    pub locked: bool,
    /// The knob clicked: all folded in (the knob stays).
    pub collapsed: bool,
    /// 2.1.41 (Loyd: "Dein Build" scrolls all the time): per part "compact" or "large"
    /// (none: "normal"), the knob's menu.
    pub size: BTreeMap<String, String>,
    /// 2.1.41: a height pulled at the window's corner (logical px at zoom 1).
    pub tall: BTreeMap<String, f64>,
    /// Umbau 2 (Loyd, 19.12.: „die Ecke ändert nur die Höhe, nicht die Breite“): a width pulled at the corner or the
    /// right edge (the window's, logical px at zoom 1); none: `WIDTH`.
    pub wide: BTreeMap<String, f64>,
    /// 2.1.50: a new install's "Einfach" – only "Was jetzt?" and the item check (lean.rs).
    pub lean: bool,
    /// Umbau: the edit mode – every overlay that is on shows with its frame and name, moves and
    /// resizes, snaps; "Fertig" locks again. Never kept (a start is never in the edit mode).
    #[serde(skip)]
    pub edit: bool,
    /// Umbau: the one card became single overlays once (`from_card`).
    pub from_card: bool,
    /// Umbau (Loyd: no question, a note once): „Deine Kästen sind jetzt einzelne Overlays“ with „Rückgängig“.
    pub card_note: bool,
    /// Umbau: „Was zeigen“ – per overlay the lines hidden (`SUBS` ids).
    pub hide: BTreeMap<String, Vec<String>>,
    /// Umbau (Stream-Profil): the overlays are left out of screen captures and recordings (OBS, Discord) –
    /// Windows' own `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`, Windows 10 2004 and later; on the
    /// screen they stay. Per profile (it is part of the layout).
    pub capture_hidden: bool,
    /// Umbau (Steuerung wie die Vorlage): overlays pinned in place – in the edit mode they stay where they are.
    pub pinned: BTreeSet<String>,
    /// Umbau: the overlay whose ⚙ is open (the stage dims the game, its settings and a live preview). Never kept.
    #[serde(skip)]
    pub gear: Option<String>,
    /// Umbau, Teil D (Loyd, 20.12.): per overlay „Nur wenn passend“ (true) or „Immer“ (false); none: its default (`FIT`).
    pub fit: BTreeMap<String, bool>,
    /// 2.3.0 (Loyd: „jedes Overlay hat seinen festen Platz“): the height kept with a place (logical px at zoom 1) – the
    /// window never grows over the next one, more content scrolls inside (`places.rs`).
    pub room: BTreeMap<String, f64>,
    /// 2.3.0: the layout's format; below 3 (2.2.0 and the test versions before): once the question „Neue Anordnung
    /// ohne Überlappung übernehmen?“ (`tidy_ask`).
    pub v: u32,
    /// 2.3.0: that question is open.
    pub tidy_ask: bool,
    /// Spieltest i (Loyd: „X Overlays passen nicht – im Panel einzeln einschalten oder kleiner stellen“): the overlays
    /// the last arrangement left out (switched off) – said in the panel and the main window until the next one.
    pub dropped: Vec<String>,
    /// 2.3.1 („Doch zeigen“): overlays the player wants although there is little room – never left out again (the others
    /// get smaller); switched off by hand or another set: no longer.
    pub wanted: BTreeSet<String>,
}

/// 2.3.1: an overlay's name as the panel shows it (for a note over the game).
pub fn part_name(part: &str, lang: &str) -> &'static str {
    const NAMES: [(&str, [&str; 3]); 20] = [
        ("info", ["Mini-Infos", "Mini info", "Mini-infos"]),
        ("quest", ["Quest / Ziel", "Quest / goal", "Quête / objectif"]),
        ("boss", ["Boss", "Boss", "Boss"]),
        ("build", ["Dein Build", "Your build", "Ton build"]),
        ("times", ["Zeiten", "Times", "Temps"]),
        ("map", ["Gebiets-Guide", "Area guide", "Guide de zone"]),
        ("keys", ["Tastenleiste", "Key bar", "Barre des touches"]),
        ("gear", ["Ausrüstung", "Gear", "Équipement"]),
        ("endgame", ["Karten-Tracker", "Map tracker", "Suivi des cartes"]),
        ("bar", ["Leiste", "Bar", "Barre"]),
        ("notes", ["Hinweise & Tipps", "Notes & tips", "Infos & astuces"]),
        ("xp", ["XP-Leiste", "XP bar", "Barre d’XP"]),
        ("cheat", ["Spickzettel", "Cheat sheet", "Aide-mémoire"]),
        ("watch", ["Stoppuhr", "Stopwatch", "Chronomètre"]),
        ("gems", ["Gemmen", "Gems", "Gemmes"]),
        ("plan", ["Build-Plan", "Build plan", "Plan du build"]),
        ("miss", ["Nicht verpassen", "Don’t miss", "À ne pas manquer"]),
        ("egplan", ["Endgame-Plan", "Endgame plan", "Plan de fin de jeu"]),
        ("lex", ["Lexikon", "Glossary", "Lexique"]),
        ("race", ["Rennen gegen Loyd", "Race against Loyd", "Course contre Loyd"]),
    ];
    let i = match lang { "en" => 1, "fr" => 2, _ => 0 };
    NAMES.iter().find(|(p, _)| *p == part).map_or("", |(_, n)| n[i])
}

/// Umbau, Teil D: the overlays with a rule for „Nur wenn passend“, and its default – only from Client.txt (the area:
/// town, hideout, map, campaign; the boss lines). Every other overlay always shows while it is on.
/// On by default where the app already chose before (nothing changes for anyone): Boss, Quest, Gebiets-Guide,
/// Nicht verpassen, Rennen, Karten-Tracker, Endgame-Plan. Loyd, 20.12.: „Zeiten“ too (in the endgame away) – the overlay
/// stays on, nobody loses it; only its act times are not shown where there are no acts.
pub const FIT: [(&str, bool); 8] = [("boss", true), ("quest", true), ("map", true), ("miss", true), ("race", true), ("times", true), ("endgame", true), ("egplan", true)];

/// Where the player is, as the log says – what „Nur wenn passend“ looks at.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Place {
    /// A town or a hideout.
    pub town: bool,
    /// A map (endgame area) now.
    pub map: bool,
    /// In the endgame (a first map done).
    pub endgame: bool,
    /// A boss of the area you are in matters (the boss box has something).
    pub boss: bool,
}

/// Umbau, Teil D: whether an overlay with „Nur wenn passend“ fits where the player is. In a town or hideout no boss
/// and no „Nicht verpassen“ (gems, the bar and the XP bar stay); in a map always the map tracker; the endgame plan only
/// in the endgame; quest, area guide, race and times only in the campaign.
pub fn fits(part: &str, at: Place) -> bool {
    match part {
        "boss" => at.boss && !at.town,
        "miss" => !at.endgame && !at.map && !at.town,
        "endgame" => at.endgame || at.map,
        "egplan" => at.endgame,
        // 2.3.0: never in a map either – exactly the other side of the endgame ones (they may share a place).
        "quest" | "map" | "race" | "times" => !at.endgame && !at.map,
        _ => true,
    }
}

/// Umbau: profiles – a whole layout per name, switched with one click ("Kampagne", "Endgame", "Stream").
pub const PROFILES_FILE: &str = "poe2-profiles.json";
pub const PROFILES: [&str; 3] = ["campaign", "endgame", "stream"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profiles {
    pub active: String,
    pub saved: BTreeMap<String, Layout>,
}

impl Profiles {
    pub fn load(dir: &Path) -> Profiles {
        let mut p: Profiles = read_json(&dir.join(PROFILES_FILE));
        if !PROFILES.contains(&p.active.as_str()) {
            p.active = PROFILES[0].into();
        }
        p
    }

    pub fn save(&self, dir: &Path) {
        if cfg!(test) {
            return;
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = crate::atomic_file::write(&dir.join(PROFILES_FILE), text.as_bytes());
        }
    }

    /// The layout of `to` in place of `lay` (kept under the active name first); a profile not used yet
    /// starts as a copy of the layout now. Returns whether it changed.
    pub fn switch(&mut self, lay: &mut Layout, to: &str) -> bool {
        if !PROFILES.contains(&to) || self.active == to {
            return false;
        }
        let edit = lay.edit;
        let mut now = lay.clone();
        now.edit = false;
        self.saved.insert(self.active.clone(), now.clone());
        let mut next = self.saved.get(to).cloned().unwrap_or(now);
        next.edit = edit;
        *lay = next;
        self.active = to.into();
        true
    }
}

/// Umbau: „Was zeigen“ – the lines of each overlay that can be hidden (the page's element ids).
/// Umbau: an id, or a class for lines drawn anew (keybar entries, gear slots, the area guide's parts).
pub const SUBS: [(&str, &[&str]); 10] = [
    ("info", &["actBar", "infoLine", "who"]),
    ("quest", &["xp", "next", "way", "legend", "restartRow", "miss", "actMiss"]),
    ("boss", &["bossNext", "tips"]),
    ("times", &["splits", "loydLine", "runRow", "share"]),
    ("endgame", &["emap", "etoday", "ehist", "eplan"]),
    ("bar", &["feat", "search", "langSeg", "guide", "phone", "bug"]),
    ("notes", &["dropsl", "livel", "tip", "foldtip", "strip"]),
    ("keys", &["kbWin", "kbItem", "kbTree", "kbCtrl"]),
    ("gear", &["gearH", "gcls"]),
    ("map", &["gl", "skw", "amleg", "amnote"]),
];

/// The lines of `part` that can be hidden.
pub fn subs_of(part: &str) -> &'static [&'static str] {
    SUBS.iter().find(|(p, _)| *p == part).map(|(_, l)| *l).unwrap_or(&[])
}

impl Layout {
    /// Umbau: a line of an overlay shown or hidden (only the known ones).
    /// Umbau, Teil D: „Nur wenn passend“ of an overlay (its default if not chosen; false for one without a rule).
    pub fn fits_only(&self, part: &str) -> bool {
        let Some((_, def)) = FIT.iter().find(|(p, _)| *p == part) else { return false };
        self.fit.get(part).copied().unwrap_or(*def)
    }

    /// „Immer“ (false) or „Nur wenn passend“ (true); only overlays with a rule, the default kept as nothing.
    pub fn set_fit(&mut self, part: &str, only: bool) {
        let Some((p, def)) = FIT.iter().find(|(p, _)| *p == part) else { return };
        if only == *def {
            self.fit.remove(*p);
        } else {
            self.fit.insert(p.to_string(), only);
        }
    }

    pub fn set_sub(&mut self, part: &str, sub: &str, show: bool) {
        if !subs_of(part).contains(&sub) {
            return;
        }
        let list = self.hide.entry(part.to_string()).or_default();
        list.retain(|x| x != sub);
        if !show {
            list.push(sub.to_string());
        }
        if list.is_empty() {
            self.hide.remove(part);
        }
    }
}

/// Umbau: how near (physical px) a window snaps to a screen edge or another window's edge.
/// 2.3.0 (Loyd: „Kästen rasten sauber an Rändern und neben anderen Kästen ein“): a little further than before (14).
pub const SNAP: i32 = 22;

/// Umbau: a window at `r` (x, y, w, h) let go: its place snapped to the screen's edges and the
/// other windows' edges (theirs and beside them) when nearer than `SNAP`.
pub fn snap(r: (i32, i32, i32, i32), others: &[(i32, i32, i32, i32)], screens: &[(i32, i32, i32, i32)]) -> (i32, i32) {
    let (x, y, w, h) = r;
    let mut xs: Vec<i32> = Vec::new();
    let mut ys: Vec<i32> = Vec::new();
    for s in screens {
        xs.extend([s.0, s.0 + s.2 - w]);
        ys.extend([s.1, s.1 + s.3 - h]);
    }
    for o in others {
        // Edges in line (left with left, right with right) and side by side (my right at its left …).
        xs.extend([o.0, o.0 + o.2 - w, o.0 + o.2, o.0 - w]);
        ys.extend([o.1, o.1 + o.3 - h, o.1 + o.3, o.1 - h]);
    }
    let best = |v: i32, list: &[i32]| list.iter().copied().filter(|c| (c - v).abs() <= SNAP).min_by_key(|c| (c - v).abs()).unwrap_or(v);
    (best(x, &xs), best(y, &ys))
}

/// Umbau: the one card (`preset: "card"`) as single overlays – the same boxes on (`card_off`: the card's
/// switches that are off, `loyd.poe2.card.<p>` = "false"), each a window; done once.
pub fn from_card(l: &mut Layout, card_off: &[&str]) -> bool {
    from_card_with(l, card_off, None)
}

/// The same, with the card's see-through for every overlay and its tip line kept off when it was off.
pub fn from_card_with(l: &mut Layout, card_off: &[&str], opacity: Option<u8>) -> bool {
    if l.preset != "card" || l.from_card {
        return false;
    }
    if let Some(o) = opacity {
        for p in PARTS {
            l.set_opacity(p, o);
        }
    }
    if card_off.contains(&"tips") {
        l.set_sub("notes", "tip", false);
    }
    let off = |p: &str| card_off.contains(&p);
    l.preset = "pro".into();
    l.on.clear();
    let pairs: [(&str, bool); 10] = [
        ("info", true),
        ("quest", !off("route")),
        ("boss", !off("boss")),
        ("build", !off("build")),
        ("times", !off("times")),
        ("map", false),
        ("keys", !off("keys")),
        ("gear", false),
        ("endgame", !off("route")),
        ("bar", !off("buttons")),
    ];
    for (p, on) in pairs {
        l.on.insert(p.into(), on);
    }
    l.collapsed = false;
    l.from_card = true;
    l.card_note = true;
    true
}

/// Umbau: „Rückgängig“ – the one card as before (not made single again).
pub fn undo_card(l: &mut Layout) {
    if l.from_card {
        l.preset = "card".into();
        l.on.clear();
    }
    l.card_note = false;
}

/// 2.1.41: a part's size in the knob's menu.
pub const SIZES: [&str; 3] = ["compact", "normal", "large"];
/// A pulled height (logical px at zoom 1) stays in this range.
pub const TALL_MIN: f64 = 90.0;
pub const TALL_MAX: f64 = 1400.0;
/// Umbau 2: an overlay's width (the window's, logical px at zoom 1) – never narrower than this, never wider than `wide_max`.
pub const WIDE_MIN: f64 = 200.0;

/// Umbau 3 (Loyd: narrow, „Dein Build“ broke its words letter by letter, the head showed only „D…“): each overlay's
/// narrowest width – its longest words and its head's buttons still fit.
pub fn wide_min(part: &str) -> f64 {
    // Umbau 4 (Loyd: „die Kopfzeile bleibt lesbar“): wide enough for the overlay's longest name (DE/EN/FR) beside the head's four
    // buttons in the edit mode (test `every_head_fits_its_name`).
    match part {
        "egplan" | "race" => 280.0,
        "quest" | "keys" | "endgame" | "notes" | "miss" | "build" => 270.0,
        "map" | "cheat" | "plan" | "gems" | "gear" | "lex" => 240.0,
        "watch" => 230.0,
        "info" | "xp" | "boss" | "times" => 220.0,
        _ => WIDE_MIN,
    }
}

pub fn wide_max(part: &str) -> f64 {
    match part {
        "xp" | "bar" | "keys" => 900.0,
        "cheat" => 800.0,
        _ => 640.0,
    }
}

/// 2.1.41: how tall a part is at most when "Kompakt" (logical px at zoom 1).
fn compact_height(part: &str) -> f64 {
    match part {
        "build" => 230.0,
        "map" => 220.0,
        "quest" | "endgame" => 190.0,
        "boss" => 160.0,
        "gear" => 160.0,
        "gems" => 180.0,
        "plan" | "egplan" | "lex" => 160.0,
        p => usual_height(p),
    }
}

impl Layout {
    /// The kept one; none yet: a player from before keeps the card as it was,
    /// a new install starts with "Einfach".
    pub fn load(dir: &Path, played_before: bool) -> Layout {
        let mut l: Layout = read_json(&dir.join(FILE));
        // 2.3.0 (Loyd: „beim ersten Start einmal anbieten: Neue Anordnung ohne Überlappung übernehmen?“): a layout from
        // before with places of its own – once the question; a new one starts in the format of 2.3.0.
        if l.v < 3 {
            l.tidy_ask = !l.places.is_empty();
            l.v = 3;
            l.save(dir);
        }
        if !PRESETS.contains(&l.preset.as_str()) {
            l.preset = if played_before { "card" } else { "simple" }.into();
            // 2.1.50: a new install's first start – lean, kept from now on.
            if !played_before && crate::loyd::new_install() {
                l.lean = true;
                l.save(dir);
            }
        }
        l
    }

    pub fn save(&self, dir: &Path) {
        if cfg!(test) {
            return;
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = crate::atomic_file::write(&dir.join(FILE), text.as_bytes());
        }
    }

    pub fn is_on(&self, part: &str) -> bool {
        // Umbau 4: a new install's start (the set „Einsteiger“) exactly – no part follows there.
        if self.is_lean() && !self.on.contains_key(part) {
            return super::lean::PARTS.contains(&part);
        }
        // Umbau 3/4: a part that came out of another one – not switched by hand yet, it follows that one (nobody loses it).
        if let Some((_, from)) = FOLLOWS.iter().find(|(p, _)| *p == part).filter(|_| !self.on.contains_key(part)) {
            return self.is_on(from);
        }
        self.on.get(part).copied().unwrap_or_else(|| if self.is_lean() { super::lean::PARTS.contains(&part) } else { preset_parts(&self.preset).contains(&part) })
    }

    /// 2.1.50: the lean "Einfach" of a new install (Profi or the card: as always).
    pub fn is_lean(&self) -> bool {
        self.lean && self.preset == "simple"
    }

    pub fn windows(&self) -> bool {
        matches!(self.preset.as_str(), "simple" | "pro")
    }

    pub fn set_preset(&mut self, preset: &str) {
        if PRESETS.contains(&preset) {
            // Umbau: the one card picked by hand stays (never made single again at the next start).
            if preset == "card" {
                self.from_card = true;
                self.card_note = false;
            }
            self.preset = preset.into();
            self.on.clear();
            self.collapsed = false;
        }
    }

    /// 2.1.38: Einfach/Profi picked anywhere (the windows' head, "Karte anpassen",
    /// the first start): with the part windows it is their preset – every window
    /// of it shows at once, own switches cleared. The one card keeps its preset.
    pub fn follow_mode(&mut self, mode: &str) -> bool {
        if self.windows() && matches!(mode, "simple" | "pro") {
            self.set_preset(mode);
            return true;
        }
        false
    }

    pub fn set_on(&mut self, part: &str, on: bool) {
        if PARTS.contains(&part) || part == ITEM {
            self.on.insert(part.into(), on);
            if !on {
                self.wanted.remove(part);
            }
        }
    }

    /// 2.3.1: „Doch zeigen“ – one left out for want of room, on again and kept from now on.
    pub fn show_anyway(&mut self, part: &str) {
        let Some(p) = known(part).filter(|p| *p != KNOB) else { return };
        self.set_on(p, true);
        self.wanted.insert(p.to_string());
        self.dropped.retain(|d| d != p);
        self.collapsed = false;
    }

    pub fn opacity(&self, part: &str) -> u8 {
        self.opacity.get(part).copied().unwrap_or(DEFAULT_OPACITY).clamp(40, 100)
    }

    pub fn set_opacity(&mut self, part: &str, v: u8) {
        if PARTS.contains(&part) {
            self.opacity.insert(part.into(), v.clamp(40, 100));
        }
    }

    /// 2.1.41: "compact", "normal" or "large" (a height pulled at the corner counts on its own).
    pub fn size_of(&self, part: &str) -> &str {
        match self.size.get(part).map(String::as_str) {
            Some("compact") => "compact",
            Some("large") => "large",
            _ => "normal",
        }
    }

    /// Kompakt / Normal / Groß picked: a pulled height of that part goes.
    pub fn set_size(&mut self, part: &str, v: &str) {
        if PARTS.contains(&part) && SIZES.contains(&v) {
            self.tall.remove(part);
            if v == "normal" {
                self.size.remove(part);
            } else {
                self.size.insert(part.into(), v.into());
            }
        }
    }

    /// A height pulled at the corner (logical px at zoom 1), kept in range.
    pub fn set_tall(&mut self, part: &str, h: f64) {
        if PARTS.contains(&part) && h.is_finite() {
            self.tall.insert(part.into(), h.clamp(TALL_MIN, TALL_MAX));
        }
    }

    /// Umbau 2: a width pulled (logical px at zoom 1), kept in range.
    pub fn set_wide(&mut self, part: &str, w: f64) {
        if PARTS.contains(&part) && w.is_finite() {
            self.wide.insert(part.into(), w.clamp(wide_min(part), wide_max(part)));
        }
    }

    /// Umbau 2: how wide a part's window is (logical px at zoom 1).
    pub fn width(&self, part: &str) -> f64 {
        self.wide.get(part).copied().unwrap_or(WIDTH).clamp(wide_min(part), wide_max(part))
    }

    /// How tall a part wants to be (logical px with the zoom `scale`) when its content
    /// needs `need`: a pulled height, else Kompakt (at most its compact height), else the content.
    pub fn want(&self, part: &str, need: f64, scale: f64) -> f64 {
        let s = scale.clamp(0.5, 2.0);
        match self.tall.get(part) {
            Some(t) => t * s,
            None if self.size_of(part) == "compact" => need.min(compact_height(part) * s),
            None => need,
        }
    }

    /// Its own height, also for a window moved by hand: pulled or Kompakt; None: by its content.
    pub fn fixed(&self, part: &str, need: f64, scale: f64) -> Option<f64> {
        (self.tall.contains_key(part) || self.size_of(part) == "compact").then(|| self.want(part, need, scale))
    }

    /// 2.1.41 (TEST-41: after the box had been moved by hand, "Normal" did not give it its size
    /// back): the height a part's window gets by itself. Moved by hand: always what it wants
    /// (pulled, Kompakt, else its content – a picked size wins over a pulled height at once);
    /// at its home place only pulled or Kompakt (else the room the layout gives).
    pub fn own_height(&self, part: &str, need: f64, scale: f64) -> Option<f64> {
        if self.places.contains_key(part) {
            Some(self.want(part, need, scale))
        } else {
            self.fixed(part, need, scale)
        }
    }

    /// Made shorter last when the screen has too little room: "Groß" and a pulled height.
    pub fn keeps(&self, part: &str) -> bool {
        self.size_of(part) == "large" || self.tall.contains_key(part)
    }

    /// How the parts draw: the preset's look; the card keeps its own switch.
    pub fn mode(&self) -> Option<&'static str> {
        match self.preset.as_str() {
            "simple" => Some("simple"),
            "pro" => Some("pro"),
            _ => None,
        }
    }

    /// The notes (update, new features, the log not found …) go into the
    /// first part that is on, so they are never lost.
    pub fn notes_in(&self) -> Option<&'static str> {
        // Umbau: their own overlay when it is on. 2.3.0 (Loyd: „Aus heißt aus“ – three hints made the mini infos huge): off,
        // only the notices the app needs go there (the page, class `must`); tips and offers show in no other box.
        ["notes", "info", "quest", "build", "times", "bar", "map", "keys", "boss", "gear", "endgame"].into_iter().find(|p| self.is_on(p))
    }

    /// Umbau 4: a ready set – every overlay on or off by it (own switches, so nothing follows any more); places, sizes,
    /// see-through stay. The one card becomes single overlays (a set means windows).
    pub fn apply_set(&mut self, name: &str) -> bool {
        let Some(want) = set_parts(name) else { return false };
        if !self.windows() {
            self.from_card = true;
        }
        // „Einsteiger“ in the quiet look (Einfach), „Standard“ and „Alles“ in the full one (Profi).
        self.preset = if name == "beginner" { "simple" } else { "pro" }.into();
        self.lean = false;
        self.wanted.clear();
        for p in PARTS.iter().chain([ITEM].iter()) {
            self.on.insert((*p).to_string(), want.contains(p));
        }
        self.collapsed = false;
        true
    }

    /// Umbau 4: the set the overlays on now match exactly (none: an own choice).
    pub fn set_now(&self) -> Option<&'static str> {
        if !self.windows() {
            return None;
        }
        SETS.into_iter().find(|n| set_parts(n).is_some_and(|w| PARTS.iter().chain([ITEM].iter()).all(|p| self.is_on(p) == w.contains(p))))
    }

    pub fn json(&self) -> serde_json::Value {
        let mut on: BTreeMap<&str, bool> = PARTS.iter().chain([ITEM].iter()).map(|p| (*p, self.is_on(p))).collect();
        // 2.3.1: the item check has a switch in the settings too – off there is off here (the chip never says „on“ wrongly).
        if super::app_dir().is_some_and(|d| super::setting(d, super::items::KEY).as_deref() == Some("false")) {
            on.insert(ITEM, false);
        }
        let opacity: BTreeMap<&str, u8> = PARTS.iter().map(|p| (*p, self.opacity(p))).collect();
        json!({
            "preset": self.preset,
            "windows": self.windows(),
            "on": on,
            "opacity": opacity,
            "locked": self.locked,
            "collapsed": self.collapsed,
            "notesIn": self.notes_in(),
            "lean": self.is_lean(),
            // 2.1.41: Kompakt / Normal / Groß and a pulled height per part.
            "size": PARTS.iter().map(|p| (*p, self.size_of(p))).collect::<BTreeMap<_, _>>(),
            "tall": self.tall,
            "wide": self.wide,
            "edit": self.edit,
            "cardNote": self.card_note,
            "room": self.room,
            "tidyAsk": self.tidy_ask,
            "tidyUndo": UNDO.lock().is_some(),
            "dropped": self.dropped,
            // Spieltest j: „Bei offenen Spielfenstern ausblenden“ (a setting, shown here for the ⚙).
            "paneHide": super::panes::on(),
            "captureHidden": self.capture_hidden,
            "hide": self.hide,
            "subs": SUBS.iter().map(|(p, l)| (*p, *l)).collect::<BTreeMap<_, _>>(),
            // Umbau: pinned overlays, the one whose ⚙ is open, and where each was put (the hub's small preview).
            "pinned": self.pinned,
            "gear": self.gear,
            "places": self.places,
            "set": self.set_now(),
            "sets": SETS,
            // Umbau, Teil D: „Immer“ / „Nur wenn passend“ of each overlay with a rule.
            "fit": FIT.iter().map(|(p, _)| (*p, self.fits_only(p))).collect::<BTreeMap<_, _>>(),
            // Spieltest k: the real places of the boxes beside the open controls (the stage draws them dashed).
            "aside": ASIDE.lock().iter().map(|(p, r)| (p.clone(), [r.0, r.1, r.2, r.3])).collect::<BTreeMap<_, _>>(),
        })
    }
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    /// Umbau, Teil D: in a town or hideout no boss and no „Nicht verpassen“; gems, the bar and the XP bar stay.
    #[test]
    fn town_hides_boss_and_dont_miss_keeps_gems_and_bars() {
        let town = Place { town: true, boss: true, ..Place::default() };
        assert!(!fits("boss", town) && !fits("miss", town));
        for p in ["gems", "bar", "xp", "build", "plan", "quest", "map", "info"] {
            assert!(fits(p, town), "{p} stays in town");
        }
        // Out in the campaign: the boss with a boss, „Nicht verpassen“ always.
        assert!(fits("boss", Place { boss: true, ..Place::default() }) && !fits("boss", Place::default()));
        assert!(fits("miss", Place::default()));
    }

    /// In a map the map tracker always – also before a first map was counted; the endgame plan only in the endgame.
    #[test]
    fn in_a_map_always_the_map_tracker() {
        let map = Place { map: true, ..Place::default() };
        assert!(fits("endgame", map) && !fits("endgame", Place::default()));
        assert!(fits("endgame", Place { endgame: true, ..Place::default() }));
        assert!(!fits("egplan", map) && fits("egplan", Place { endgame: true, map: true, ..Place::default() }));
        // Campaign parts not in the endgame (with „Nur wenn passend“); „Zeiten“ too, once chosen.
        for p in ["quest", "map", "race", "times", "miss"] {
            assert!(!fits(p, Place { endgame: true, ..Place::default() }), "{p}");
        }
    }

    /// Defaults: where the app chose before and „Zeiten“ (Loyd, 20.12.), „Nur wenn passend“; every overlay without a rule „Immer“.
    /// The choice is kept per overlay, the default as nothing; an old layout reads with the defaults.
    #[test]
    fn defaults_choice_and_old_layouts() {
        let mut l = Layout::default();
        for (p, d) in FIT {
            assert_eq!(l.fits_only(p), d, "{p}");
        }
        for p in ["gems", "xp", "bar", "build", "plan", "lex", "cheat", "watch", "info", "keys", "gear", "notes"] {
            assert!(!l.fits_only(p), "{p} has no rule");
        }
        assert!(l.fits_only("times"), "Loyd, 20.12.: Zeiten only when it fits by default");
        l.set_fit("boss", false);
        l.set_fit("times", false);
        l.set_fit("gems", true);
        assert!(!l.fits_only("boss") && !l.fits_only("times") && !l.fits_only("gems"));
        assert_eq!(l.fit.len(), 2, "only overlays with a rule are kept");
        l.set_fit("boss", true);
        assert!(l.fits_only("boss") && !l.fit.contains_key("boss"), "the default is kept as nothing");
        let old: Layout = serde_json::from_str(r#"{"preset":"pro","on":{"boss":true}}"#).unwrap();
        assert!(old.fits_only("boss") && old.fits_only("times"), "an old layout: the overlay stays on, only the rule is new");
        assert!(old.on.get("boss").copied().unwrap_or(false));
        let back: Layout = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(back.fit, l.fit);
        assert_eq!(l.json()["fit"]["times"], false);
        assert_eq!(l.json()["fit"].as_object().map(|m| m.len()), Some(FIT.len()));
    }

    /// The setting on the overlay's own page in the main window (DE/EN/FR), and the server's call.
    #[test]
    fn the_setting_in_the_panels_gear_too() {
        // Loyd, 20.12.: also in the ⚙ of the Alt+E panel (the stage's settings), same call and words.
        let st = include_str!("../stage.html");
        assert!(st.contains("    fitRow(p, lay) +") && st.contains("do=fit&v=${encodeURIComponent(p)}&on=${b.dataset.fit}"));
        assert_eq!(st.matches("rule: { boss: ").count(), 3, "DE, EN, FR");
        assert!(st.contains("data-tip=\"stFit\""));
    }

    #[test]
    fn the_setting_on_the_overlays_page() {
        let hub = include_str!("../hub.html");
        assert!(hub.contains("fitRow(p, lay)") && hub.contains("layout(`do=fit&v=${encodeURIComponent(p)}&on=${on}`)"));
        assert_eq!(hub.matches("fit: { show: ").count(), 3, "DE, EN, FR");
        for (p, _) in FIT {
            assert_eq!(hub.matches(&format!("{p}: \"")).count() >= 3, true, "{p}: a rule sentence in each language");
        }
        let sv = include_str!("server.rs");
        assert!(sv.contains("Some(\"fit\") => lay.set_fit("));
        let m = include_str!("mod.rs");
        assert!(m.contains("if !self.x.layout.fits_only(part) {\n            return true;"));
    }
}

/// A part's window label ("loyd-poe2-p-quest"; the knob "loyd-poe2-p-knob").
pub fn label(part: &str) -> String {
    format!("loyd-poe2-p-{part}")
}

/// Every label of a part window, the knob last.
pub fn labels() -> Vec<String> {
    PARTS.iter().chain([KNOB].iter()).map(|p| label(p)).collect()
}

pub fn part_of(label: &str) -> Option<&'static str> {
    let p = label.strip_prefix("loyd-poe2-p-")?;
    PARTS.iter().chain([KNOB].iter()).copied().find(|x| *x == p)
}

/// The part as the page names it (only ours).
pub fn known(part: &str) -> Option<&'static str> {
    PARTS.iter().chain([KNOB].iter()).copied().find(|x| *x == part)
}

/// How tall each part usually is (logical px at zoom 1), to lay them out.
pub fn usual_height(part: &str) -> f64 {
    match part {
        KNOB => KNOB_SIZE,
        "info" => 156.0,
        "quest" | "endgame" => 270.0,
        // Spieltest i (Loyd: „Wenn man ein Overlay aktiviert, soll es alles zeigen oder zumindest vieles“): what each
        // shows whole in the Vorführ-Modus (measured); its least is its core (places::core_height).
        "boss" => 280.0,
        // Umbau 2 (Loyd: „Dein Build war beim Start zu niedrig, Text abgeschnitten“): its usual content.
        // Umbau 3: without the gems (their own overlay) – the point, its way, the Ascendancy with its sketch.
        "build" => 620.0,
        "gems" => 480.0,
        // Umbau 4: the parts out of the build, the quest, the endgame, the bar and the times.
        "plan" => 290.0,
        "miss" => 190.0,
        "egplan" => 300.0,
        "lex" => 200.0,
        "race" => 76.0,
        "map" => 300.0,
        "times" => 280.0,
        // loyd-overlay: Spieltest s – four lines (Ctrl in town).
        "keys" => 112.0,
        "bar" => 168.0,
        "gear" => 220.0,
        "notes" => 120.0,
        // Umbau 2, Teil C: the XP light, the stopwatch, the Spickzettel.
        "xp" => 60.0,
        "watch" => 62.0,
        "cheat" => 260.0,
        _ => 120.0,
    }
}

/// Parts that may get shorter (they scroll) when the screen has too little room –
/// in groups, the first group first (the guide and the build), the quest last.
/// Umbau 2 (Loyd: „Dein Build“ cut off at the start): the build gives way only after the guide, the gear, the times and
/// the boss.
pub const SHRINKS: [&[&str]; 4] = [&["map", "gear", "gems", "plan", "egplan", "lex"], &["times", "boss", "miss"], &["build"], &["quest", "endgame"]];
/// Where a part starts (see `plan`), never off the screen.
pub fn home(part: &str, on: &[&str], w: f64, h: f64, scale: f64) -> (f64, f64) {
    // 2.3.0: its place in the arrangement of the overlays `on` (places.rs) – the same the game gets.
    let lay = Layout { preset: "pro".into(), ..Layout::default() };
    let on: Vec<&'static str> = PARTS.iter().copied().filter(|p| on.contains(p)).collect();
    places::arrange_fit(&lay, &on, w, h, scale).0.get(part).map_or((w * 0.012, h * 0.2), |(x, y, _)| (*x, *y))
}

/// Whether a window at `place` with `size` can be reached: at least 60×30 px
/// of it on one of the screens (x, y, w, h). A monitor removed or a lower
/// resolution: false, and it is brought back.
#[cfg(test)]
#[test]
fn a_window_is_pulled_in_from_the_edge() {
    let one = [(0, 0, 1920, 1080)];
    assert_eq!(pull_in((-120, 300), (260, 400), &one), (0, 300), "half off the left edge");
    assert_eq!(pull_in((1800, 900), (260, 400), &one), (1660, 680), "bottom right");
    assert_eq!(pull_in((100, 100), (260, 400), &one), (100, 100), "inside: unchanged");
    let two = [(0, 0, 2560, 1440), (-1920, 0, 1920, 1080)];
    assert_eq!(pull_in((-1500, 200), (260, 400), &two), (-1500, 200), "on the left monitor");
    assert_eq!(pull_in((-30, 200), (260, 400), &two), (0, 200), "across two screens: onto the one it is on mostly");
}

pub fn reachable(place: (i32, i32), size: (i32, i32), screens: &[(i32, i32, i32, i32)]) -> bool {
    let (x, y) = place;
    let (w, h) = (size.0.max(1), size.1.max(1));
    screens.iter().any(|&(sx, sy, sw, sh)| {
        let ix = (x + w).min(sx + sw) - x.max(sx);
        let iy = (y + h).min(sy + sh) - y.max(sy);
        ix >= w.min(60) && iy >= h.min(30) && y >= sy - 10
    })
}

/// 2.1.47 (Loyd live: a red element half off the left edge, "…CHEN"): a window wholly on the screen it
/// is on the most – pulled in from an edge, never cut off. Without screens: as it was.
pub fn pull_in(place: (i32, i32), size: (i32, i32), screens: &[(i32, i32, i32, i32)]) -> (i32, i32) {
    let (x, y) = place;
    let (w, h) = (size.0.max(1), size.1.max(1));
    let overlap = |&(sx, sy, sw, sh): &(i32, i32, i32, i32)| ((x + w).min(sx + sw) - x.max(sx)).max(0) as i64 * ((y + h).min(sy + sh) - y.max(sy)).max(0) as i64;
    match screens.iter().max_by_key(|s| overlap(s)) {
        Some(&(sx, sy, sw, sh)) => (x.clamp(sx, (sx + sw - w).max(sx)), y.clamp(sy, (sy + sh - h).max(sy))),
        None => place,
    }
}

// ------------------------------------------------------------ the windows

fn screens(w: &tauri::WebviewWindow) -> Vec<(i32, i32, i32, i32)> {
    w.available_monitors().unwrap_or_default().iter().map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).collect()
}

/// The parts that are on (their windows), for the layout.
/// Umbau 2: each overlay's home place on a Full HD screen (logical px) – the main window's small preview draws an
/// overlay not moved yet there, as the game would show it.
/// With each one's height there (logical px): the usual one, never more than the room down to the next window.
pub fn homes(lay: &Layout, scale: f64) -> BTreeMap<&'static str, (f64, f64, f64)> {
    homes_on(lay, scale, screen_size())
}

/// Umbau 2: the game's screen now (also before the game ran: the screen it will be on), kept for `screen_size`.
/// Asks Windows through the window system – never while the module's state is locked (games.rs calls it).
pub fn screen_now() -> (f64, f64) {
    use tauri::Manager;
    let m = super::app_handle().and_then(|a| a.webview_windows().into_values().next()).and_then(|w| game_monitor(&w));
    if let Some(m) = m {
        let f = m.scale_factor().max(0.5);
        *SCREEN.lock() = (m.size().width as f64 / f, m.size().height as f64 / f);
    }
    screen_size()
}

/// Umbau 2: `homes` on a screen of `sw`×`sh` logical px (the game's, as the layout saw it last).
pub fn homes_on(lay: &Layout, scale: f64, (sw, sh): (f64, f64)) -> BTreeMap<&'static str, (f64, f64, f64)> {
    // 2.3.0: the same arrangement the game gets (`places.rs`) – the knob left out.
    let on = on_parts(lay);
    places::arrange_fit(lay, &on, sw, sh, scale).0.into_iter().filter(|(p, _)| *p != KNOB).collect()
}

fn on_parts(lay: &Layout) -> Vec<&'static str> {
    PARTS.iter().copied().filter(|p| lay.is_on(p)).collect()
}

/// The screen the game is on (its window's middle), else the primary one.
pub fn game_monitor(w: &tauri::WebviewWindow) -> Option<tauri::Monitor> {
    let mons = w.available_monitors().unwrap_or_default();
    if let Some((gx, gy)) = crate::loyd::games::poe2_center() {
        if let Some(m) = mons.iter().find(|m| {
            let (p, s) = (m.position(), m.size());
            gx >= p.x && gx < p.x + s.width as i32 && gy >= p.y && gy < p.y + s.height as i32
        }) {
            return Some(m.clone());
        }
    }
    w.primary_monitor().ok().flatten().or_else(|| w.current_monitor().ok().flatten())
}

/// The home place in physical px on the game's screen (2.1.37b: laid out for
/// that screen's size and the parts that are on).
fn home_physical(w: &tauri::WebviewWindow, part: &str, lay: &Layout, scale: f64) -> (i32, i32) {
    match game_monitor(w) {
        Some(m) => {
            let f = m.scale_factor().max(0.5);
            let (lw, lh) = (m.size().width as f64 / f, m.size().height as f64 / f);
            // 2.3.0: its place in the arrangement of the overlays that are on (`places.rs`).
            let (x, y) = places::arrange_fit(lay, &on_parts(lay), lw, lh, scale).0.get(part).map_or((lw * 0.012, lh * 0.2), |(x, y, _)| (*x, *y));
            (m.position().x + (x * f) as i32, m.position().y + (y * f) as i32)
        }
        None => (40, 160),
    }
}

/// The window of `part`, built when first needed (like the card).
fn ensure(app: &tauri::AppHandle, port: u16, part: &str, lay: &Layout, scale: f64) -> Option<tauri::WebviewWindow> {
    let place = lay.places.get(part).copied();
    use tauri::Manager;
    let l = label(part);
    if let Some(w) = app.get_webview_window(&l) {
        return Some(w);
    }
    let url = format!("http://127.0.0.1:{port}/poe2?view=overlay&part={part}").parse().ok()?;
    let (w0, h0) = if part == KNOB { (KNOB_SIZE, KNOB_SIZE) } else { (lay.width(part) * scale, 120.0) };
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, &l, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
    .title(format!("loyd.gg Overlay — {part}"))
    .inner_size(w0, h0)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focused(false)
    .visible(false)
    .build();
    match built {
        Ok(w) => {
            let size = w.outer_size().map(|s| (s.width as i32, s.height as i32)).unwrap_or((326, 120));
            let on = screens(&w);
            let at = place.filter(|p| reachable(*p, size, &on)).map(|p| pull_in(p, size, &on)).unwrap_or_else(|| home_physical(&w, part, lay, scale));
            let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
            let _ = w.set_ignore_cursor_events(true);
            crate::loyd::diag::line(&format!("part window built: {part}"));
            Some(w)
        }
        Err(e) => {
            crate::loyd::diag::line(&format!("part window {part}: not created: {e}"));
            None
        }
    }
}

/// Shown, hidden, built: what each part window should be now. `all`: the
/// overlay shows at all (PoE2 the game shown and in front, not hidden by F7).
pub fn sync(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>, all: bool, in_menu: bool) {
    use tauri::Manager;
    let (lay, port, scale) = {
        let s = state.lock();
        (s.x.layout.clone(), s.port, s.scale)
    };
    let Some(port) = port else { return };
    // 2.1.37b: at the character selection only the knob shows.
    // Umbau: in the edit mode every overlay that is on shows (folded in or not, with something to show or not).
    let parts_on = all && lay.windows() && (!lay.collapsed || lay.edit) && !in_menu;
    // Only the parts that are on are asked whether they have something to show.
    let relevant: Vec<bool> = {
        let s = state.lock();
        // 2.3.0: in the edit mode and the Vorführ-Modus every one that is on – but of two sharing a place (campaign and
        // endgame) only the one that fits now: never two over each other.
        PARTS.iter().map(|p| parts_on && lay.is_on(p) && shows(&lay, p, super::demo::on(), &|q| s.part_relevant(q))).collect()
    };
    // Spieltest j (Loyd: „Overlays, die unter einem offenen Spielfenster liegen, verschwinden kurz“): the ones under the
    // game's inventory or gem cutting step aside while it is open (panes.rs; never in the edit mode or the Vorführ-Modus).
    let open = if parts_on && super::panes::on() && !lay.edit && !super::demo::on() { super::panes::open_now() } else { Vec::new() };
    let veiled: BTreeSet<String> = if open.is_empty() { BTreeSet::new() } else { veiled_now(app, &open) };
    *VEILED.lock() = veiled.clone();
    let mut shown = SHOWN.lock();
    let mut base = BASE.lock();
    let mut flipped = false;
    for (i, part) in PARTS.iter().chain([KNOB].iter()).enumerate() {
        let want0 = if *part == KNOB { all } else { relevant[i] };
        // Only a change of what shows by itself moves the neighbours – not stepping aside for a game window.
        if *part != KNOB && base.insert(part.to_string(), want0) != Some(want0) {
            flipped = true;
        }
        let want = want0 && !veiled.contains(*part);
        let l = label(part);
        // What we set last (only this code shows or hides them): no question to the window.
        if shown.get(&l).copied() == Some(want) {
            continue;
        }
        match app.get_webview_window(&l) {
            Some(w) => {
                if want {
                    let _ = w.show();
                    let _ = w.set_ignore_cursor_events(true);
                } else if closes(&lay, part) {
                    // Umbau (Loyd: „ausgeschaltete Overlays ganz schließen“): switched off – the window goes, its
                    // WebView with it (memory); switched on again, it is built anew.
                    let _ = w.destroy();
                } else {
                    let _ = w.hide();
                }
                shown.insert(l, want);
            }
            None if want => {
                if let Some(w) = ensure(app, port, part, &lay, scale) {
                    capture_hide(&w, lay.capture_hidden);
                    let _ = w.show();
                    let _ = w.set_ignore_cursor_events(true);
                    shown.insert(l, true);
                }
            }
            None => {
                shown.insert(l, false);
            }
        }
    }
    drop(shown);
    drop(base);
    if flipped && !lay.edit {
        // Spieltest i, C: one shows or hides now – its neighbours get its room or give it back.
        let (app, state) = (app.clone(), state.clone());
        std::thread::spawn(move || relayout(&app, &state));
    }
    // Umbau: the grid over the game while editing (and the ⚙ settings).
    stage(app, port, all && lay.windows() && lay.edit && !in_menu, lay.gear.is_some());
    // Umbau (Stream-Profil): the capture setting changed (another profile, the switch) – every window of ours.
    let mut cap = CAPTURE.lock();
    if *cap != Some(lay.capture_hidden) {
        *cap = Some(lay.capture_hidden);
        for l in PARTS.iter().chain([KNOB].iter()).map(|p| label(p)).chain([super::WINDOW_LABEL.to_string(), super::ITEM_LABEL.to_string()]) {
            if let Some(w) = app.get_webview_window(&l) {
                capture_hide(&w, lay.capture_hidden);
            }
        }
    }
}

/// Umbau (Stream-Profil): a window left out of captures, or back in. Only our own windows; nothing of the game.
#[cfg(windows)]
pub fn capture_hide(w: &tauri::WebviewWindow, hide: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};
    if let Ok(h) = w.hwnd() {
        unsafe {
            let _ = SetWindowDisplayAffinity(HWND(h.0), if hide { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
        }
    }
}

#[cfg(not(windows))]
pub fn capture_hide(_w: &tauri::WebviewWindow, _hide: bool) {}

/// The capture setting applied last to the windows (none yet: apply).
static CAPTURE: Mutex<Option<bool>> = Mutex::new(None);

/// Umbau: a part window not wanted is closed (not only hidden) when the player switched it off or the
/// one card is used; one that only has nothing to show right now (a boss gone) is hidden – it comes back often.
pub fn closes(lay: &Layout, part: &str) -> bool {
    part != KNOB && (!lay.windows() || !lay.is_on(part))
}

/// 2.1.37: which part windows show now, as `sync` set them (the mouse watcher
/// looks only at these, without asking each window 16 times a second).
static SHOWN: Mutex<BTreeMap<String, bool>> = Mutex::new(BTreeMap::new());
/// Spieltest j: what would show without the game's windows (a change there moves the neighbours), and the ones stepped
/// aside for a game window now.
static BASE: Mutex<BTreeMap<String, bool>> = Mutex::new(BTreeMap::new());
static VEILED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Spieltest j: the overlays whose window lies under one of the game's windows `open` (their places on the screen
/// against the game's picture).
fn veiled_now(app: &tauri::AppHandle, open: &[super::panes::Pane]) -> BTreeSet<String> {
    use tauri::Manager;
    let Some((gx, gy, gw, gh)) = super::panes::game_rect() else { return BTreeSet::new() };
    PARTS
        .iter()
        .filter_map(|p| {
            let w = app.get_webview_window(&label(p))?;
            let (pos, size) = (w.outer_position().ok()?, w.outer_size().ok()?);
            let r = ((pos.x - gx) as f64, (pos.y - gy) as f64, size.width as f64, size.height as f64);
            super::panes::covered(p, r, open, gw as f64, gh as f64).then(|| p.to_string())
        })
        .collect()
}

/// Spieltest k: the boxes standing beside the open controls now, with their real places (logical px on the game's
/// screen) – the stage draws those dashed.
static ASIDE: Mutex<BTreeMap<String, (f64, f64, f64, f64)>> = Mutex::new(BTreeMap::new());


pub fn shown_labels() -> Vec<String> {
    SHOWN.lock().iter().filter(|(_, v)| **v).map(|(k, _)| k.clone()).collect()
}

/// A part's height as its content needs (CSS px, before the zoom). 2.1.37e (the
/// WebView2 resize leak): at its home place a window is as tall as its place in
/// the layout (`slot`) – it is not resized when its content changes; the rest stays
/// see-through and lets clicks through. Moved by hand: `steady_height`.
pub fn size(app: &tauri::AppHandle, part: &str, h: f64, scale: f64, slot: Option<f64>, fixed: Option<f64>) {
    use tauri::Manager;
    // TEST-41: never while a window is pulled or moved (the pull sets its size itself).
    if DRAGGING.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let Some(w) = app.get_webview_window(&label(part)) else { return };
    if part == KNOB {
        return;
    }
    let max = super::max_height(&w);
    let f = w.scale_factor().unwrap_or(1.0).max(0.5);
    let now = w.outer_size().map(|z| z.height as f64 / f).unwrap_or(0.0);
    // 2.1.41: moved by hand with its own height (pulled or Kompakt): that height.
    let want = match (slot.filter(|s| *s >= 60.0), fixed) {
        (Some(s), _) => s,
        (None, Some(f)) => f,
        (None, None) => super::steady_height(now, h.clamp(30.0, 1600.0)),
    }
    .min(max);
    if (want - now).abs() > 1.0 {
        // Umbau 2: its width as it is (pulled or not – `relayout` sets it).
        let wide = w.outer_size().map(|z| z.width as f64 / f).unwrap_or(WIDTH * scale);
        let _ = w.set_size(tauri::LogicalSize::new(wide, want));
    }
}

/// 2.1.37b (TEST-29: the mini infos grew over the quest window – the old card
/// "shimmered through"): the windows at their home place laid out again with
/// their real heights, so none lies over another. Moved by hand: stays.
pub fn relayout(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    // Never while a window is being dragged (it is not kept yet: it would jump back).
    if DRAGGING.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    // Umbau (2.3.0): one at a time – each sees the places the one before kept (`free_spot` below).
    let _one = RELAYOUT.lock();
    let (lay, scale) = { let s = state.lock(); (s.x.layout.clone(), s.scale) };
    if !lay.windows() {
        return;
    }
    let Some(any) = PARTS.iter().chain([KNOB].iter()).find_map(|p| app.get_webview_window(&label(p))) else { return };
    let Some(m) = game_monitor(&any) else { return };
    let f = m.scale_factor().max(0.5);
    let (lw, lh) = (m.size().width as f64 / f, m.size().height as f64 / f);
    *SCREEN.lock() = (lw, lh);
    let s = scale.clamp(0.5, 2.0);
    // Umbau 2: each window as wide as its part (pulled, or the usual).
    for p in PARTS {
        let Some(w) = app.get_webview_window(&label(p)) else { continue };
        if let Ok(z) = w.outer_size() {
            let want = lay.width(p) * s;
            if (z.width as f64 / f - want).abs() > 1.5 {
                let _ = w.set_size(tauri::LogicalSize::new(want, z.height as f64 / f));
            }
        }
    }
    // What each content needs (its page says it, before it scrolls); not known yet: the usual.
    // Never the window's height now – a window made shorter would stay short.
    let need = state.lock().x.part_need.clone();
    // 2.1.41: as tall as each wants (Kompakt, a pulled height); Groß and pulled ones shrink last.
    let heights: BTreeMap<&str, f64> = PARTS.iter().map(|p| (*p, lay.want(p, need.get(*p).copied().unwrap_or(usual_height(p) * s), scale))).collect();
    // 2.3.0 (Loyd: „Jedes Overlay hat seinen eigenen festen Platz. Wer es einschaltet, sieht es sofort am richtigen Platz –
    // ohne Überlappung, ohne Verschieben.“): every overlay that is on gets a place and a height of its own, kept
    // (`places.rs`). Nothing placed yet (a new install, „Aufräumen“, a set tidied): the whole arrangement. Else one
    // switched on: its standard place – where it stands when all are on –, or, taken by one seen at the same time, the
    // nearest free spot outside the game's places. No spot at all: everything anew. Kept also in the Vorführ-Modus: the
    // places are the player's layout (the same he gets in the game), no state of the game.
    let mut lay = lay;
    let mut scale = scale;
    let on = on_parts(&lay);
    let unplaced: Vec<&'static str> = on.iter().copied().filter(|p| !lay.places.contains_key(*p)).collect();
    let phys = |x: f64, y: f64| (m.position().x + (x * f).round() as i32, m.position().y + (y * f).round() as i32);
    let screen = (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32);
    let mut settled: Vec<(&'static str, (i32, i32), f64)> = Vec::new();
    let mut whole = !on.is_empty() && unplaced.len() == on.len();
    if !whole && !unplaced.is_empty() {
        let (std, _, _) = places::arrange_fit(&lay, &PARTS, lw, lh, scale);
        let zones: Vec<(i32, i32, i32, i32)> = places::keep_out(lw, lh)
            .iter()
            .map(|z| {
                let (x, y) = phys(z.0, z.1);
                (x, y, (z.2 * f).round() as i32, (z.3 * f).round() as i32)
            })
            .collect();
        let rect = |p: &str, at: (i32, i32), room: Option<f64>| {
            let h = room.map_or_else(|| lay.tall.get(p).map_or(usual_height(p) * s, |t| t * s), |r| r * s);
            (at.0, at.1, (lay.width(p) * s * f).round() as i32, (h * f).round() as i32)
        };
        let step = (GRID * f).round().max(1.0) as i32;
        for p in &unplaced {
            let me = places::seen(&lay, p);
            let mut taken: Vec<(i32, i32, i32, i32)> = zones.clone();
            // Spieltest i (Loyd: „Nichts unter den eigenen loyd.gg-Knopf“).
            let (kx, ky, ks) = places::knob(lw, lh, scale);
            let (kx, ky) = phys(kx, ky);
            taken.push((kx, ky, (ks * f).round() as i32, (ks * f).round() as i32));
            for q in on.iter().filter(|q| *q != p && places::together(me, places::seen(&lay, q))) {
                if let Some(at) = lay.places.get(*q) {
                    taken.push(rect(q, *at, lay.room.get(*q).copied()));
                }
                if let Some((_, at, r)) = settled.iter().find(|(x, _, _)| x == q) {
                    taken.push(rect(q, *at, Some(*r)));
                }
            }
            // Never less than its core (Spieltest i).
            let least = places::core_height(p);
            let want = lay.tall.get(*p).copied().unwrap_or_else(|| usual_height(p)).max(least);
            let start = std.get(p).map_or(phys(lw * 0.012, lh * 0.2), |(x, y, _)| phys(*x, *y));
            let mut found = None;
            for room in [want, (want + least) / 2.0, least] {
                let r = rect(p, start, Some(room));
                let inside = r.0 >= screen.0 && r.1 >= screen.1 && r.0 + r.2 <= screen.0 + screen.2 && r.1 + r.3 <= screen.1 + screen.3;
                if inside && !taken.iter().any(|t| hits(r, *t)) {
                    found = Some((start, room));
                    break;
                }
                if let Some(at) = free_spot(start, (r.2, r.3), &taken, screen, step) {
                    found = Some((at, room));
                    break;
                }
            }
            match found {
                Some((at, room)) => settled.push((p, at, room)),
                None => {
                    whole = true;
                    break;
                }
            }
        }
    }
    let mut dropped: Vec<&'static str> = Vec::new();
    if whole {
        // Spieltest i: one just switched on is never left out.
        let mut keep: Vec<&str> = if unplaced.len() == on.len() { Vec::new() } else { unplaced.clone() };
        // 2.3.1: nor one the player asked for with „Doch zeigen“.
        keep.extend(on.iter().copied().filter(|p| lay.wanted.contains(*p)));
        settled.clear();
        // Loyd (Punkt 12): a new install – no UI size chosen yet – starts with the one that fits the screen.
        if !state.lock().dir_path().join("poe2-scale.json").exists() {
            scale = places::first_scale(lh);
        }
        let fit = places::plan(&lay, &on, lw, lh, scale, f, &keep);
        let (plan, s_used, ok) = (fit.places, fit.scale, fit.ok);
        if ok {
            // Spieltest i (Loyd: „erst dann die unwichtigsten Overlays weglassen – mit klarem Hinweis im Panel“).
            dropped = fit.dropped;
            for p in &dropped {
                lay.set_on(p, false);
            }
            lay.dropped = dropped.iter().map(|p| p.to_string()).collect();
            for p in &on {
                if let Some((x, y, h)) = plan.get(p) {
                    settled.push((p, phys(*x, *y), h / s_used));
                }
            }
            scale = s_used;
        }
    }
    let s = scale.clamp(0.5, 2.0);
    for (p, at, room) in &settled {
        lay.places.insert(p.to_string(), *at);
        lay.room.insert(p.to_string(), *room);
        if whole {
            lay.tall.remove(*p);
        }
        if let Some(w) = app.get_webview_window(&label(p)) {
            if w.outer_position().is_ok_and(|q| (q.x - at.0).abs() > 2 || (q.y - at.1).abs() > 2) {
                let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
            }
        }
    }
    let scaled = {
        let mut st = state.lock();
        let scaled = (st.scale - scale).abs() > 0.001;
        if scaled {
            // Too little room for all of them: the whole overlay a little smaller (kept).
            st.scale = scale;
            let _ = crate::atomic_file::write(&st.dir_path().join("poe2-scale.json"), scale.to_string().as_bytes());
        }
        if whole && !dropped.is_empty() {
            for p in &dropped {
                st.x.layout.set_on(p, false);
            }
            st.x.layout.dropped = lay.dropped.clone();
            // 2.3.1: said over the game too, once it is seen (mod.rs `dropped_words`).
            st.x.drop_wait = true;
            crate::loyd::diag::line(&format!("parts: left out (no room): {}", dropped.join(", ")));
        } else if whole {
            st.x.layout.dropped.clear();
        }
        if !settled.is_empty() || (whole && !dropped.is_empty()) {
            for (p, at, room) in &settled {
                st.x.layout.places.insert(p.to_string(), *at);
                st.x.layout.room.insert(p.to_string(), *room);
                if whole {
                    st.x.layout.tall.remove(*p);
                }
            }
            let dir = st.dir_path().to_path_buf();
            st.x.layout.save(&dir);
            crate::loyd::diag::line(&format!("parts: placed {} ({})", settled.iter().map(|(p, _, _)| *p).collect::<Vec<_>>().join(", "), if whole { "all anew" } else { "standard place or the nearest free spot" }));
        }
        st.dirty = true;
        scaled
    };
    // Each placed one no taller than its room (more content scrolls inside); a pulled height is its own.
    let max: BTreeMap<String, f64> = on
        .iter()
        .filter(|p| lay.places.contains_key(**p) && !lay.tall.contains_key(**p))
        .filter_map(|p| lay.room.get(*p).map(|r| (*p, r * s)))
        .map(|(p, r)| (p.to_string(), lay.fixed(p, heights.get(p).copied().unwrap_or(r), scale).map_or(r, |fx| r.min(fx)).max(40.0)))
        .collect();
    let capped: BTreeSet<String> = max.keys().cloned().collect();
    // Spieltest i, C (Loyd: „Hat ein Overlay gerade nichts zu zeigen, bekommen seine Nachbarn in derselben Spalte seinen
    // Platz; kommt wieder Inhalt, bekommt es ihn zurück“): the places and heights of now.
    let mut max = max;
    let moves = reflow_now(state, &lay, &mut max, f, places::gap(lw) * f);
    // 2.1.38: a window whose room changed gets its new height at once.
    let changed: Vec<(String, f64)> = {
        let mut st = state.lock();
        let changed = max.iter().filter(|(p, m)| st.x.part_max.get(*p).is_none_or(|o| (*o - **m).abs() > 1.0)).map(|(p, m)| (p.clone(), *m)).collect();
        if st.x.part_max != max {
            st.x.part_max = max;
            st.dirty = true;
        }
        changed
    };
    for (part, m) in changed {
        size(app, &part, m, scale, Some(m), None);
    }
    let homed: BTreeSet<String> = moves.iter().map(|m| m.0.clone()).collect();
    for (p, to) in moves {
        if let Some(w) = app.get_webview_window(&label(&p)) {
            if let Ok(q) = w.outer_position() {
                if (q.x - to.0).abs() > 2 || (q.y - to.1).abs() > 2 {
                    glide(&w, (q.x, q.y), to);
                }
            }
        }
    }
    // 2.1.41: a window moved by hand without a room of its own (kept from before 2.3.0) gets what it wants.
    for p in PARTS.iter().filter(|p| lay.places.contains_key(**p) && !capped.contains(**p)) {
        if need.contains_key(*p) || lay.fixed(p, 0.0, scale).is_some() {
            if let Some(fh) = lay.own_height(p, need.get(*p).copied().unwrap_or(usual_height(p) * s), scale) {
                size(app, p, fh, scale, None, Some(fh));
            }
        }
    }
    // Spieltest k (Loyd: „Panel ganz rechts. Kästen, deren Platz unter dem Panel liegt, werden nur solange das Panel offen
    // ist links neben dem Panel angezeigt (echter Platz als gestrichelter Rahmen); bei ‚Fertig‘ springen sie zurück“): in
    // the edit mode (the controls open) those boxes stand beside the controls; their place stays theirs. Done: the moves
    // above (`reflow_now`) bring every window home.
    let mut aside_now: BTreeMap<String, (f64, f64, f64, f64)> = BTreeMap::new();
    if lay.edit {
        let (cx, cy, ch) = super::controls_place(lw, lh);
        let boxes: Vec<(&str, (f64, f64, f64, f64))> = on
            .iter()
            .filter_map(|p| {
                let at = lay.places.get(*p)?;
                let z = app.get_webview_window(&label(p))?.outer_size().ok()?;
                Some((*p, ((at.0 - m.position().x) as f64 / f, (at.1 - m.position().y) as f64 / f, z.width as f64 / f, z.height as f64 / f)))
            })
            .collect();
        for (p, (x, y)) in places::aside(&boxes, (cx, cy, super::CONTROLS_W, ch), lw, lh, places::gap(lw)) {
            let Some(real) = boxes.iter().find(|b| b.0 == p).map(|b| b.1) else { continue };
            if let Some(w) = app.get_webview_window(&label(&p)) {
                let _ = w.set_position(tauri::PhysicalPosition::new(m.position().x + (x * f).round() as i32, m.position().y + (y * f).round() as i32));
                aside_now.insert(p, real);
            }
        }
    }
    if *ASIDE.lock() != aside_now {
        // Done (or no longer under the controls): one that stood aside goes back to its place – unless the moves above
        // (`reflow_now`, none in the Vorführ-Modus) brought it already.
        let back: Vec<String> = ASIDE.lock().keys().filter(|p| !aside_now.contains_key(*p) && !homed.contains(*p)).cloned().collect();
        for p in back {
            if let (Some(at), Some(w)) = (lay.places.get(&p), app.get_webview_window(&label(&p))) {
                let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
            }
        }
        *ASIDE.lock() = aside_now;
        state.lock().dirty = true;
    }
    check_overlaps(app, state);
    if scaled {
        // The widths with the new size – once this one has let go.
        let (app, state) = (app.clone(), state.clone());
        std::thread::spawn(move || relayout(&app, &state));
    }
}

/// Spieltest i, C: what `places::reflow` gave last – for the places it was made on, in that area, with those shown.
struct Reflowed {
    base: BTreeMap<String, (f64, f64, f64)>,
    area: Option<String>,
    shown: BTreeSet<String>,
    out: BTreeMap<String, (f64, f64, f64)>,
}
static REFLOWED: Mutex<Option<Reflowed>> = Mutex::new(None);

/// Spieltest i, C: the neighbours of an overlay with nothing to show get its room (`places::reflow`) – anew only at an
/// area change or when one shows again (then at once, it gets its room back); one that goes empty in the middle of a
/// fight leaves its room as it is until the next area (Loyd: „ohne dass etwas springt, während der Spieler kämpft“).
/// Never in the edit mode or the Vorführ-Modus (every one shows there). Changes `max` (logical px); each placed one's
/// window place now (physical px).
fn reflow_now(state: &Arc<Mutex<Poe2>>, lay: &Layout, max: &mut BTreeMap<String, f64>, f: f64, gap: f64) -> Vec<(String, (i32, i32))> {
    if lay.edit || super::demo::on() {
        *REFLOWED.lock() = None;
        return Vec::new();
    }
    let shown_now = SHOWN.lock().clone();
    let (empty, need, area) = {
        let s = state.lock();
        (s.x.part_empty.clone(), s.x.part_need.clone(), s.run.area_id.clone())
    };
    let at: BTreeMap<String, (f64, f64, f64)> = max.iter().filter_map(|(p, h)| lay.places.get(p).map(|xy| (p.clone(), (xy.0 as f64, xy.1 as f64, h * f)))).collect();
    // Stepped aside for a game window counts as shown (its place stays its own).
    let veiled = VEILED.lock().clone();
    let shown: BTreeSet<String> = at.keys().filter(|p| (shown_now.get(&label(p)) == Some(&true) || veiled.contains(*p)) && !empty.contains(*p)).cloned().collect();
    let mut r = REFLOWED.lock();
    let redo = match r.as_ref() {
        None => true,
        Some(x) => x.base != at || x.area != area || shown.iter().any(|p| !x.shown.contains(p)),
    };
    if redo {
        let out = places::reflow(&at, &|p| shown.contains(p), &|p| need.get(p).map(|n| n * f), gap);
        if !out.is_empty() {
            crate::loyd::diag::line(&format!("parts: room of the empty ones to {}", out.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
        *r = Some(Reflowed { base: at.clone(), area, shown, out });
    }
    let out = r.as_ref().map(|x| x.out.clone()).unwrap_or_default();
    for (p, (_, _, h)) in &out {
        max.insert(p.clone(), h / f);
    }
    at.iter().map(|(p, (x, y, _))| (p.clone(), out.get(p).map_or((*x as i32, *y as i32), |o| (o.0.round() as i32, o.1.round() as i32)))).collect()
}

/// Spieltest i, C („sanft“): a window moved to its new place in a few small steps.
fn glide(w: &tauri::WebviewWindow, from: (i32, i32), to: (i32, i32)) {
    let w = w.clone();
    std::thread::spawn(move || {
        for i in 1..=6 {
            let k = i as f64 / 6.0;
            let x = from.0 + ((to.0 - from.0) as f64 * k).round() as i32;
            let y = from.1 + ((to.1 - from.1) as f64 * k).round() as i32;
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    });
}

/// 2.3.0: an endgame overlay on the same place as a campaign one that is on (they share it; only one shows).
pub fn twin(lay: &Layout, part: &str) -> bool {
    places::seen(lay, part) == places::Seen::Endgame
        && lay.places.get(part).is_some_and(|at| PARTS.iter().any(|q| *q != part && lay.is_on(q) && places::seen(lay, q) == places::Seen::Campaign && lay.places.get(*q) == Some(at)))
}

/// 2.3.0: whether an overlay that is on shows now. In the game: by its rule („Nur wenn passend“). In the edit mode every
/// one – of two sharing a place only the one that fits now. In the Vorführ-Modus every one – of two sharing a place the
/// campaign one (the example plays in act 2). Never two over each other.
pub fn shows(lay: &Layout, p: &str, demo: bool, relevant: &dyn Fn(&str) -> bool) -> bool {
    if demo {
        return !twin(lay, p);
    }
    if !lay.edit || twin(lay, p) {
        return relevant(p);
    }
    match PARTS.iter().copied().find(|t| *t != p && twin(lay, t) && lay.places.get(*t) == lay.places.get(p)) {
        Some(t) => !relevant(t),
        None => true,
    }
}

/// 2.3.0 (Loyd: „Aufräumen … mit Rückgängig“): the places, heights, widths and UI size before the last „Aufräumen“.
type Undo = (BTreeMap<String, (i32, i32)>, BTreeMap<String, f64>, BTreeMap<String, f64>, BTreeMap<String, f64>, f64);
static UNDO: Mutex<Option<Undo>> = Mutex::new(None);

/// „Aufräumen“: every overlay that is on anew, without overlap (the places, heights and widths forgotten, `relayout`
/// lays them out again); kept before it for „Rückgängig“. Answers the update's question too.
pub fn tidy(l: &mut Layout, scale: f64) {
    *UNDO.lock() = Some((l.places.clone(), l.room.clone(), l.tall.clone(), l.wide.clone(), scale));
    l.places.clear();
    l.room.clear();
    l.tall.clear();
    l.wide.clear();
    l.tidy_ask = false;
    l.dropped.clear();
}

/// „Rückgängig“ after „Aufräumen“: everything as before; the UI size it had then (None: nothing to undo).
pub fn untidy(l: &mut Layout) -> Option<f64> {
    let (places, room, tall, wide, scale) = UNDO.lock().take()?;
    l.places = places;
    l.room = room;
    l.tall = tall;
    l.wide = wide;
    Some(scale)
}

/// Umbau (2.3.0): `relayout` one at a time (it is called from several places at once while the windows are made).
static RELAYOUT: Mutex<()> = Mutex::new(());

/// Whether two screen rects (x, y, w, h) lie over each other – edges touching (snapped side by side) are no overlap.
pub fn hits(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    let ix = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let iy = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    ix > 3 && iy > 3
}

/// Umbau (2.3.0): the nearest spot to `at` on a grid of `step` px where a window of `size` lies wholly on `screen`
/// and over none of `taken` (x, y, w, h); none when nothing is free.
pub fn free_spot(at: (i32, i32), size: (i32, i32), taken: &[(i32, i32, i32, i32)], screen: (i32, i32, i32, i32), step: i32) -> Option<(i32, i32)> {
    let step = step.max(1);
    let (sx, sy, sw, sh) = screen;
    let fits = |x: i32, y: i32| x >= sx && y >= sy && x + size.0 <= sx + sw && y + size.1 <= sy + sh && !taken.iter().any(|r| hits((x, y, size.0, size.1), *r));
    let reach = (sw.max(sh) / step) + 1;
    for ring in 0..=reach {
        let mut best: Option<((i32, i32), i64)> = None;
        for dy in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs() != ring && dy.abs() != ring {
                    continue;
                }
                let (x, y) = (at.0 + dx * step, at.1 + dy * step);
                if fits(x, y) {
                    let d = (dx as i64).pow(2) + (dy as i64).pow(2);
                    if best.is_none_or(|(_, bd)| d < bd) {
                        best = Some(((x, y), d));
                    }
                }
            }
        }
        if let Some((p, _)) = best {
            return Some(p);
        }
    }
    None
}

/// Umbau 2: the endgame and the quest share one place in the game (never both at once) – in the edit mode the endgame
/// stands apart, its header says it.
pub fn shares_place(lay: &Layout) -> bool {
    apart(lay, lay.edit)
}

/// Teil C: whether the endgame stands beside the quest when `both` show at once – the edit mode, the Vorführ-Modus
/// (there both show; never one over the other).
pub fn apart(lay: &Layout, both: bool) -> bool {
    both && lay.is_on("quest") && lay.is_on("endgame") && !lay.places.contains_key("endgame")
}

/// Umbau 2: the game's screen (logical px) as the layout saw it last – the main window's editor draws the overlays
/// not moved yet where they start on it.
static SCREEN: Mutex<(f64, f64)> = Mutex::new((1920.0, 1080.0));

pub fn screen_size() -> (f64, f64) {
    *SCREEN.lock()
}

/// Umbau 2 (Loyd: „überlappen zwei, nur einen roten Rand zeigen, nichts verschieben“): which shown overlays lie over
/// another one – by what each shows (its card, `rects`), not its see-through window. Screen rects (x, y, w, h).
pub fn overlapping(r: &[(String, (i32, i32, i32, i32))]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (i, (a, ra)) in r.iter().enumerate() {
        for (b, rb) in &r[i + 1..] {
            // Edges touching (snapped side by side) are no overlap.
            let ix = (ra.0 + ra.2).min(rb.0 + rb.2) - ra.0.max(rb.0);
            let iy = (ra.1 + ra.3).min(rb.1 + rb.3) - ra.1.max(rb.1);
            if ix > 3 && iy > 3 {
                out.insert(a.clone());
                out.insert(b.clone());
            }
        }
    }
    out
}

/// `overlapping` for the windows shown now; kept for the pages (`overlap`, the red frame in the edit mode).
pub fn check_overlaps(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    let rects = state.lock().x.rects.clone();
    let now: Vec<(String, (i32, i32, i32, i32))> = shown_labels()
        .iter()
        .filter_map(|l| part_of(l).filter(|p| *p != KNOB).map(|p| (l, p)))
        .filter_map(|(l, p)| {
            let w = app.get_webview_window(l)?;
            let at = w.outer_position().ok()?;
            let r = rects.get(l).and_then(|v| v.first().copied())?;
            // 2.3.0: what shows – a card taller than its window scrolls inside it, the rest is not on the screen.
            let h = r.3.min(w.outer_size().ok()?.height as i32 - r.1);
            (r.2 > 0 && h > 0).then(|| (p.to_string(), (at.x + r.0, at.y + r.1, r.2, h)))
        })
        .collect();
    let o = overlapping(&now);
    let mut s = state.lock();
    if s.x.overlap != o {
        s.x.overlap = o;
        s.dirty = true;
    }
}

/// Umbau 2 (Loyd, 19.12.: „Größer ziehen/Verschieben schiebt die anderen weg – Gebiets-Guide, Zeiten und Endgame
/// zusammengequetscht“): as soon as one overlay is moved or resized, every other one keeps the place and size it has
/// now; nothing moves by itself any more. `now`: each overlay at its home place – its top left (physical px), its
/// height and what its content needs (logical px; 0: not shown). Made shorter by the layout: it keeps that height.
pub fn freeze(l: &mut Layout, now: &[(&str, (i32, i32), f64, f64)], scale: f64) -> bool {
    let s = scale.clamp(0.5, 2.0);
    let mut changed = false;
    // The endgame shares the quest's place (never both at once): it keeps following the quest.
    let follows = l.is_on("quest") && !l.places.contains_key("endgame");
    for (p, at, h, need) in now {
        if !PARTS.contains(p) || l.places.contains_key(*p) || (*p == "endgame" && follows) {
            continue;
        }
        l.places.insert(p.to_string(), *at);
        if *h > 0.0 && *h + 4.0 < *need && !l.tall.contains_key(*p) {
            l.set_tall(p, h / s);
        }
        changed = true;
    }
    changed
}

/// `freeze` with the windows as they are now (not shown: its home place).
pub fn freeze_now(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    let (lay, scale, need) = {
        let s = state.lock();
        (s.x.layout.clone(), s.scale, s.x.part_need.clone())
    };
    let any = app.webview_windows().into_values().next();
    let shown = shown_labels();
    let mut now: Vec<(&str, (i32, i32), f64, f64)> = Vec::new();
    for p in PARTS.iter().copied().filter(|p| lay.is_on(p) && !lay.places.contains_key(*p)) {
        let w = app.get_webview_window(&label(p)).filter(|_| shown.contains(&label(p)));
        match w {
            Some(w) => {
                let f = w.scale_factor().unwrap_or(1.0).max(0.5);
                let (Ok(at), Ok(z)) = (w.outer_position(), w.outer_size()) else { continue };
                let h = z.height as f64 / f;
                now.push((p, (at.x, at.y), h, need.get(p).copied().unwrap_or(h)));
            }
            None => {
                if let Some(w) = any.as_ref() {
                    now.push((p, home_physical(w, p, &lay, scale), 0.0, 0.0));
                }
            }
        }
    }
    let mut s = state.lock();
    if freeze(&mut s.x.layout, &now, scale) {
        let dir = s.dir_path().to_path_buf();
        s.x.layout.save(&dir);
        s.dirty = true;
        crate::loyd::diag::line(&format!("parts: {} kept in place", now.len()));
    }
}

/// 2.1.41 (Loyd: the boxes could not be made taller): pulled at its corner while the button
/// is held (not while "Fixieren"), then kept per part. TEST-41 (the new size showed only after
/// letting go): a golden frame of the new size follows the pointer at once – the page draws it
/// (`window.__pull`, every `PULL_FRAME`) – and the window itself changes at most twice per
/// pull: taller up to the screen's limit when pulled below its end (room for the frame), and to
/// the new height when let go. The WebView2 resize leak (2.1.37e): 1–2 changes per pull instead
/// of one every 150 ms; measured in MESSUNG-2.1.41.md.
pub const PULL_FRAME: std::time::Duration = std::time::Duration::from_millis(15);

/// The page's frame while pulling: its width and height (logical px), or none when let go.
pub fn pull_js(wh: Option<(f64, f64)>) -> String {
    match wh {
        Some((w, h)) => format!("window.__pull && window.__pull({:.0}, {:.0})", h, w),
        None => "window.__pull && window.__pull(null)".into(),
    }
}

/// Umbau 2: the new width while pulling: from the window's left edge to the pointer, in range.
pub fn pulled_width(left: f64, pointer: f64, scale: f64, part: &str) -> f64 {
    let s = scale.clamp(0.5, 2.0);
    (pointer - left).clamp(wide_min(part) * s, wide_max(part) * s)
}

/// The new height while pulling: from the window's top to the pointer (logical px),
/// kept in range at zoom `scale` and never taller than `max`.
pub fn pulled_height(top: f64, pointer: f64, scale: f64, max: f64) -> f64 {
    let s = scale.clamp(0.5, 2.0);
    (pointer - top).clamp(TALL_MIN * s, (TALL_MAX * s).min(max.max(TALL_MIN * s)))
}

#[cfg(windows)]
/// Umbau 2 (Loyd: „die Ecke ändert nur die Höhe“): `axis` "both" – the corner, width and height like a Windows window;
/// "w" the right edge, "h" the bottom edge.
pub fn resize(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>, part: &str, axis: &str) {
    use tauri::Manager;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    if !movable(&state.lock().x.layout) || !PARTS.contains(&part) {
        return;
    }
    let Some(w) = app.get_webview_window(&label(part)) else { return };
    // Umbau 2: the others stay where they are (and so does this one).
    freeze_now(app, state);
    let (app, state, part, axis) = (app.clone(), state.clone(), part.to_string(), axis.to_string());
    DRAGGING.store(true, std::sync::atomic::Ordering::SeqCst);
    std::thread::spawn(move || {
        let held = || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000 != 0;
        let cursor = || {
            let mut p = POINT::default();
            unsafe { GetCursorPos(&mut p) }.ok().map(|_| (p.x, p.y))
        };
        let scale = state.lock().scale;
        let f = w.scale_factor().unwrap_or(1.0).max(0.5);
        let max = super::max_height(&w);
        let (left, top) = w.outer_position().map(|p| (p.x as f64 / f, p.y as f64 / f)).unwrap_or((0.0, 0.0));
        let (mut now_w, mut now) = w.outer_size().map(|z| (z.width as f64 / f, z.height as f64 / f)).unwrap_or((WIDTH * scale, 0.0));
        let (mut want_w, mut want) = (now_w, now);
        let mut shown = (f64::NAN, f64::NAN);
        while held() {
            if let Some((x, y)) = cursor() {
                if axis != "w" {
                    want = pulled_height(top, y as f64 / f, scale, max);
                }
                if axis != "h" {
                    want_w = pulled_width(left, x as f64 / f, scale, &part);
                }
                // Beyond the window's end: once as large as it may get (transparent), so the frame fits.
                if want > now + 1.0 || want_w > now_w + 1.0 {
                    now_w = now_w.max(wide_max(&part) * scale);
                    now = now.max(max);
                    let _ = w.set_size(tauri::LogicalSize::new(now_w, now));
                }
                if !((want - shown.1).abs().le(&1.0) && (want_w - shown.0).abs().le(&1.0)) {
                    let _ = w.eval(&pull_js(Some((want_w, want))));
                    shown = (want_w, want);
                }
            }
            std::thread::sleep(PULL_FRAME);
        }
        if (want - now).abs() > 1.0 || (want_w - now_w).abs() > 1.0 {
            let _ = w.set_size(tauri::LogicalSize::new(want_w, want));
        }
        let _ = w.eval(&pull_js(None));
        DRAGGING.store(false, std::sync::atomic::Ordering::SeqCst);
        {
            let mut s = state.lock();
            let dir = s.dir_path().to_path_buf();
            let z = scale.clamp(0.5, 2.0);
            if axis != "w" {
                s.x.layout.set_tall(&part, want / z);
            }
            if axis != "h" {
                s.x.layout.set_wide(&part, want_w / z);
            }
            s.x.layout.save(&dir);
            s.dirty = true;
        }
        relayout(&app, &state);
    });
}

#[cfg(not(windows))]
pub fn resize(_app: &tauri::AppHandle, _state: &Arc<Mutex<Poe2>>, _part: &str, _axis: &str) {}

/// Moved with the pointer while the button is held (not while "Fixieren"),
/// then its place kept.
/// Umbau (Loyd, 19.12.: „Verschieben nur noch im Bearbeiten-Modus“): windows move and resize only in the
/// edit mode (Alt+E → Bearbeiten); outside it they are always fixed.
pub fn movable(l: &Layout) -> bool {
    l.edit
}

/// Umbau: this overlay moves now – the edit mode, and not pinned.
pub fn movable_part(l: &Layout, part: &str) -> bool {
    movable(l) && !l.pinned.contains(part)
}

/// Umbau 2 (Loyd, 19.12.: „auch außerhalb des Panels verschieben – ein Griff oben am Overlay“): `free` – moved by its
/// handle outside the edit mode (never when pinned).
pub fn drag(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>, part: &str, free: bool) {
    use tauri::Manager;
    // The Item-Check window comes only after Strg+C (never in the edit mode): it moves as before.
    let ok = {
        let l = &state.lock().x.layout;
        movable_part(l, part) || (free && PARTS.contains(&part) && !l.pinned.contains(part))
    };
    if part != ITEM && !ok {
        return;
    }
    if part != ITEM {
        freeze_now(app, state);
    }
    let l = if part == ITEM { super::ITEM_LABEL.to_string() } else { label(part) };
    let Some(w) = app.get_webview_window(&l) else { return };
    let (state, part) = (state.clone(), part.to_string());
    DRAGGING.store(true, std::sync::atomic::Ordering::SeqCst);
    let before = w.outer_position().ok().map(|p| (p.x, p.y));
    std::thread::spawn(move || {
        super::drag_follow(&w, None);
        DRAGGING.store(false, std::sync::atomic::Ordering::SeqCst);
        // 2.1.37c: only a real move is kept – a click (to fold, to tick) is no move,
        // and the window keeps following the layout.
        if let Some(p) = w.outer_position().ok().filter(|p| moved(before, (p.x, p.y))) {
            // Umbau: in the edit mode it snaps to the screen's and the other windows' edges.
            let mut p = (p.x, p.y);
            if state.lock().x.layout.edit {
                if let Ok(size) = w.outer_size() {
                    let others: Vec<(i32, i32, i32, i32)> = shown_labels()
                        .iter()
                        .filter(|l| l.as_str() != w.label())
                        .filter_map(|l| w.app_handle().get_webview_window(l))
                        .filter_map(|o| Some((o.outer_position().ok()?, o.outer_size().ok()?)))
                        .map(|(a, b)| (a.x, a.y, b.width as i32, b.height as i32))
                        .collect();
                    let mut to = snap((p.0, p.1, size.width as i32, size.height as i32), &others, &screens(&w));
                    // Umbau 2 (Loyd: „mit Einrasten am Raster“): no edge near – onto the grid the stage shows.
                    if to == p {
                        to = on_grid(p, w.scale_factor().unwrap_or(1.0));
                    }
                    if to != p {
                        let _ = w.set_position(tauri::PhysicalPosition::new(to.0, to.1));
                        p = to;
                    }
                }
            }
            // 2.3.0 (Loyd: „beim Loslassen auf einem anderen Kasten rutscht er auf den nächsten freien Platz“): let go over
            // one that can show at the same time – the nearest free spot on this screen.
            if let (Ok(size), Some(mon)) = (w.outer_size(), w.current_monitor().ok().flatten()) {
                let lay = state.lock().x.layout.clone();
                let me = places::seen(&lay, &part);
                let near: Vec<(i32, i32, i32, i32)> = shown_labels()
                    .iter()
                    .filter(|l| part_of(l).is_some_and(|q| q != part && q != KNOB && places::together(me, places::seen(&lay, q))))
                    .filter_map(|l| w.app_handle().get_webview_window(l))
                    .filter_map(|o| Some((o.outer_position().ok()?, o.outer_size().ok()?)))
                    .map(|(a, b)| (a.x, a.y, b.width as i32, b.height as i32))
                    .collect();
                let me_r = (p.0, p.1, size.width as i32, size.height as i32);
                if near.iter().any(|o| hits(me_r, *o)) {
                    let screen = (mon.position().x, mon.position().y, mon.size().width as i32, mon.size().height as i32);
                    let step = (GRID * mon.scale_factor().max(0.5)).round().max(1.0) as i32;
                    if let Some(to) = free_spot(p, (me_r.2, me_r.3), &near, screen, step) {
                        let _ = w.set_position(tauri::PhysicalPosition::new(to.0, to.1));
                        p = to;
                        crate::loyd::diag::line(&format!("parts: {part} let go over another – to the nearest free spot"));
                    }
                }
            }
            {
                let mut s = state.lock();
                s.x.layout.places.insert(part, p);
                let dir = s.dir_path().to_path_buf();
                s.x.layout.save(&dir);
                s.dirty = true;
            }
            check_overlaps(w.app_handle(), &state);
        }
    });
}

/// Umbau 2: the stage's grid (`GRID` logical px) in physical px.
pub const GRID: f64 = 14.0;

pub fn on_grid(p: (i32, i32), factor: f64) -> (i32, i32) {
    let g = (GRID * factor.max(0.5)).round().max(1.0);
    (((p.0 as f64 / g).round() * g) as i32, ((p.1 as f64 / g).round() * g) as i32)
}

/// Whether a window was really moved (more than a few pixels), not just clicked.
pub fn moved(before: Option<(i32, i32)>, after: (i32, i32)) -> bool {
    before.is_none_or(|b| (b.0 - after.0).abs() > 3 || (b.1 - after.1).abs() > 3)
}

/// 2.1.37b: a part window is being dragged now (no layout meanwhile).
static DRAGGING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Umbau: after a profile switch – every window to the place its profile kept (the others follow `relayout`).
pub fn apply_places(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    let places = state.lock().x.layout.places.clone();
    for (part, at) in places {
        if let Some(w) = app.get_webview_window(&label(&part)) {
            let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
        }
    }
    *SHOWN.lock() = BTreeMap::new();
    relayout(app, state);
}

/// Every window back where it starts ("Anordnung zurücksetzen").
pub fn reset(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    let (lay, scale) = {
        let mut s = state.lock();
        s.x.layout.places.clear();
        // Umbau 2: home places are laid out for the usual width. 2.3.0: and with their standard heights.
        s.x.layout.wide.clear();
        s.x.layout.room.clear();
        s.x.layout.tall.clear();
        let dir = s.dir_path().to_path_buf();
        s.x.layout.save(&dir);
        (s.x.layout.clone(), s.scale)
    };
    for part in PARTS.iter().chain([KNOB].iter()) {
        if let Some(w) = app.get_webview_window(&label(part)) {
            let at = home_physical(&w, part, &lay, scale);
            let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
        }
    }
    // With their real heights at once (none over another).
    relayout(app, state);
    crate::loyd::diag::line("parts: places reset");
}

/// Umbau: one overlay back to its home place (its ↺ in the edit mode): its place and pulled height forgotten.
pub fn reset_one(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>, part: &str) {
    use tauri::Manager;
    let (lay, scale) = {
        let mut s = state.lock();
        s.x.layout.places.remove(part);
        s.x.layout.tall.remove(part);
        s.x.layout.wide.remove(part);
        s.x.layout.room.remove(part);
        let dir = s.dir_path().to_path_buf();
        s.x.layout.save(&dir);
        (s.x.layout.clone(), s.scale)
    };
    if let Some(w) = app.get_webview_window(&label(part)) {
        let at = home_physical(&w, part, &lay, scale);
        let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
    }
    relayout(app, state);
}

/// Umbau: the stage – one see-through window over the game's screen while the controls are open: a fine grid
/// (clicks go through to the game and the overlays), or with an overlay's ⚙ the game dimmed, its settings and a
/// live preview (then it takes the clicks; a click beside closes it).
pub const STAGE_LABEL: &str = "loyd-poe2-stage";
static STAGE: Mutex<Option<(bool, bool)>> = Mutex::new(None);

pub fn stage(app: &tauri::AppHandle, port: u16, show: bool, gear: bool) {
    use tauri::Manager;
    let mut now = STAGE.lock();
    if *now == Some((show, gear)) {
        return;
    }
    *now = Some((show, gear));
    let w = match app.get_webview_window(STAGE_LABEL) {
        Some(w) => w,
        None if show => {
            let Ok(url) = format!("http://127.0.0.1:{port}/stage").parse() else { return };
            let built = crate::platform::window::share_process(
                tauri::WebviewWindowBuilder::new(app, STAGE_LABEL, tauri::WebviewUrl::External(url)),
                crate::platform::ProcessGroup::Plugins,
            )
            .title("loyd.gg Overlay — stage")
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .visible(false)
            .build();
            match built {
                Ok(w) => w,
                Err(e) => {
                    crate::loyd::diag::line(&format!("stage window: not created: {e}"));
                    return;
                }
            }
        }
        None => return,
    };
    if !show {
        let _ = w.hide();
        return;
    }
    // Over the whole screen of the game.
    if let Some(m) = game_monitor(&w) {
        let _ = w.set_position(tauri::PhysicalPosition::new(m.position().x, m.position().y));
        let _ = w.set_size(tauri::PhysicalSize::new(m.size().width, m.size().height));
    }
    let _ = w.set_ignore_cursor_events(!gear);
    let _ = w.show();
    if gear {
        let _ = w.set_focus();
    } else {
        // The controls on the right stay in front of the grid.
        if let Some(p) = app.get_webview_window("loyd-panel").filter(|p| p.is_visible().unwrap_or(false)) {
            let _ = p.set_always_on_top(false);
            let _ = p.set_always_on_top(true);
        }
    }
}

/// Windows off every screen now (a monitor removed, another resolution):
/// back to their home place. Every 2 seconds while they show.
pub fn rescue(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    let (lay, scale) = { let s = state.lock(); (s.x.layout.clone(), s.scale) };
    let mut moved = Vec::new();
    for part in PARTS.iter().chain([KNOB].iter()) {
        let Some(w) = app.get_webview_window(&label(part)) else { continue };
        if !w.is_visible().unwrap_or(false) {
            continue;
        }
        let (Ok(p), Ok(sz)) = (w.outer_position(), w.outer_size()) else { continue };
        let sc = screens(&w);
        if !sc.is_empty() && !reachable((p.x, p.y), (sz.width as i32, sz.height as i32), &sc) {
            let at = home_physical(&w, part, &lay, scale);
            let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
            moved.push(*part);
        }
    }
    // The card too (it only checked its place at the start).
    if let Some(w) = app.get_webview_window(super::WINDOW_LABEL).filter(|w| w.is_visible().unwrap_or(false)) {
        if let (Ok(p), Ok(sz)) = (w.outer_position(), w.outer_size()) {
            let sc = screens(&w);
            if !sc.is_empty() && !reachable((p.x, p.y), (sz.width as i32 / 2, 120), &sc) {
                let _ = w.set_position(tauri::PhysicalPosition::new(super::HOME.0, super::HOME.1));
                moved.push("card");
            }
        }
    }
    if !moved.is_empty() {
        crate::loyd::diag::line(&format!("parts: brought back onto the screen: {moved:?}"));
        let mut s = state.lock();
        for p in &moved {
            s.x.layout.places.remove(*p);
        }
        let dir = s.dir_path().to_path_buf();
        s.x.layout.save(&dir);
    }
}

/// The rectangle (physical px) of the window to put another one beside: the
/// card when it shows, else the part last used (its window), else the knob.
pub fn anchor_rect(app: &tauri::AppHandle, last: Option<&str>) -> Option<(i32, i32, i32, i32)> {
    use tauri::Manager;
    let cands: Vec<String> = last.map(label).into_iter().chain([label("quest"), label("info"), label(KNOB)]).collect();
    for l in cands {
        if let Some(w) = app.get_webview_window(&l).filter(|w| w.is_visible().unwrap_or(false)) {
            if let (Ok(p), Ok(sz)) = (w.outer_position(), w.outer_size()) {
                return Some((p.x, p.y, sz.width as i32, sz.height as i32));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.1.51b (TEST-51: „Dein Build“ could not be moved – „schon wieder“): every part window has a place to
    /// drag it that works. A box (with a heading) moves by its heading, which stays on top while the box
    /// scrolls and alone shows the move cursor; a window without one moves anywhere off its buttons. The
    /// place is kept after a real move.
    #[test]
    fn the_fold_arrows_are_clicks_never_a_move() {
        // 2.1.53 (TEST-53: the arrow ▾ in a box's heading could not be clicked – the window moved instead): in the
        // box windows the press on the heading's arrow is let through as a click (before the heading's move).
        let page = include_str!("page.html");
        let down = &page[page.find("if (PART) document.addEventListener(\"mousedown\"").unwrap()..];
        let down = &down[..down.find("\n});").unwrap()];
        let chev = down.find("if (e.target.closest(\".bxh .chev\")) return;").expect("the arrow is no move");
        assert!(chev < down.find("const head = e.target.closest(\".bxh\");").unwrap(), "before the heading moves the window");
        assert!(page.contains("const boxHead = (icon, text, right, fold) =>") && page.contains("<span class=\"chev\">"), "every box's arrow is the same .chev");
        // The tree preview's arrow lies above the map.
        assert!(page.contains(".build .bway .wtog { z-index: 3; position: absolute;"));
    }

    #[test]
    fn every_window_can_be_dragged_and_keeps_its_place() {
        let page = include_str!("page.html");
        let boxes = [("quest", "id=\"now\""), ("map", "id=\"mapSec\""), ("endgame", "id=\"endg\""), ("boss", "id=\"bossSec\""), ("build", "id=\"build\""), ("gear", "id=\"gearSec\""), ("times", "id=\"timesSec\""), ("gems", "id=\"gemsSec\"")];
        for (part, id) in boxes {
            let at = page.find(id).unwrap_or_else(|| panic!("{part}: its box"));
            let tag = &page[at..at + page[at..].find('>').unwrap()];
            assert!(tag.contains(&format!("data-p=\"{part}\"")), "{part}: shown in its own window");
            let section = &page[at..at + page[at..].find("</section>").unwrap()];
            // The build box writes its heading itself (every state: picking, none, a build).
            let headed = section.contains("class=\"bxh") || (part == "gems" && page.contains("const head = `<h3 class=\"bxh\">${boxHead(\"gem\", t.secGems")) || (part == "build" && page.matches("<h3 class=\"bxh").count() >= 1 && page.contains("const head = `<h3 class=\"bxh fh hit\" data-fold=\"build\""));
            assert!(headed, "{part}: a heading to drag it by");
        }
        // Umbau 2, Teil C: the XP light, the Spickzettel and the stopwatch have no heading either.
        for part in ["info", "bar", "keys", "notes", "xp", "cheat", "watch"] {
            assert!(page.contains(&format!("data-p=\"{part}\"")), "{part}: a window without a heading moves anywhere");
        }
        // Umbau 4: the Build-Plan writes its heading itself; „Nicht verpassen“ and the Lexikon get their name from the page
        // (`splitParts`), the race and the endgame plan their own box – all small, no heading, they move anywhere.
        assert!(page.contains("const html = `<h3 class=\"bxh\">${boxHead(\"check\", t.secPlan"));
        assert!(page.contains("[[\"miss\", \"miss\", \"quest\"], [\"actMiss\", \"miss\", \"quest\"], [\"gloss\", \"lex\", \"bar\"]]"));
        for part in ["race", "egplan", "plan"] {
            assert!(page.contains(&format!("hidden data-p=\"{part}\"")), "{part}: its own box");
        }
        assert_eq!(PARTS.len(), boxes.len() + 7 + 5, "every part is checked");
        // The heading drags; nothing else in a box with one; buttons and fields never.
        let down = &page[page.find("if (PART) document.addEventListener(\"mousedown\"").unwrap()..];
        let down = &down[..down.find("\n});").unwrap()];
        assert!(down.contains("const head = e.target.closest(\".bxh\");") && down.contains("call(\"/poe2/drag\");"));
        assert!(down.contains("if (e.button !== 0 || preview || !(s && s.layout && s.layout.edit)) return;"), "only the edit mode moves");
        // It stays on top while the box scrolls; the move cursor only where dragging works.
        assert!(page.contains("body.part .box > .bxh { position: sticky; top: 0;"));
        assert!(page.contains("body.part.headed:not(.locked) .card { cursor: default; }") && page.contains("body.part.headed:not(.locked) .card .bxh { cursor: move; }"));
        assert!(page.contains("document.body.classList.toggle(\"headed\", [...document.querySelectorAll(\".bxh\")].some((h) => h.offsetParent));"));
        // A real move is kept (a click is none).
        let src = include_str!("parts.rs");
        let drag = &src[src.find("pub fn drag(").unwrap()..];
        let drag = &drag[..drag.find("\n}").unwrap()];
        assert!(drag.contains("s.x.layout.places.insert(part, p);") && drag.contains("s.x.layout.save(&dir);"));
        assert!(moved(Some((10, 10)), (30, 10)) && !moved(Some((10, 10)), (11, 12)));
        // And the place is written with the layout and read back.
        let mut l = Layout::default();
        l.places.insert("build".into(), (120, 340));
        let back: Layout = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(back.places.get("build"), Some(&(120, 340)));
    }

    #[test]
    fn presets_choose_the_parts_and_switches_win() {
        let mut l = Layout { preset: "simple".into(), ..Default::default() };
        assert!(l.is_on("quest") && l.is_on("boss") && l.is_on("info") && l.is_on(ITEM));
        assert!(!l.is_on("map") && !l.is_on("build"));
        assert_eq!(l.mode(), Some("simple"));
        l.set_on("map", true);
        l.set_on("boss", false);
        assert!(l.is_on("map") && !l.is_on("boss"));
        l.set_preset("pro");
        assert!(l.is_on("map") && l.is_on("boss") && l.is_on("keys"), "a preset sets its own parts again");
        // 2.1.38: Profi shows every Profi window, the guide too; the gear by its switch.
        // Umbau 2, Teil C: the Spickzettel and the stopwatch by their own switch too.
        assert!(PARTS.iter().filter(|p| !["gear", "cheat", "watch"].contains(p)).all(|p| l.is_on(p)) && !l.is_on("gear") && !l.is_on("cheat") && !l.is_on("watch"));
        l.set_preset("card");
        assert!(!l.windows() && l.mode().is_none());
        l.set_preset("nonsense");
        assert_eq!(l.preset, "card");
        l.set_on("nonsense", true);
        assert!(!l.on.contains_key("nonsense"));
    }

    /// 2.1.38 (a tester switched Einfach → Profi and got no area guide): the
    /// switch on the windows' head or in "Karte anpassen" is the windows' preset.
    #[test]
    fn profi_picked_anywhere_shows_every_window_at_once() {
        let mut l = Layout { preset: "simple".into(), ..Default::default() };
        l.set_on("quest", false);
        assert!(l.follow_mode("pro"));
        assert_eq!(l.preset, "pro");
        assert!(PARTS.iter().filter(|p| !["gear", "cheat", "watch"].contains(p)).all(|p| l.is_on(p)) && l.is_on(ITEM), "every Profi window, the area guide (map) too");
        assert!(l.follow_mode("simple"));
        assert!(!l.is_on("map") && l.is_on("quest"));
        // The one card keeps its preset (its own Einfach/Profi draws it).
        let mut c = Layout { preset: "card".into(), ..Default::default() };
        assert!(!c.follow_mode("pro") && c.preset == "card");
        assert!(!l.follow_mode("card") && !l.follow_mode("rubbish") && l.preset == "simple");
    }

    #[test]
    fn a_new_install_starts_simple_and_a_player_from_before_keeps_the_card() {
        let dir = std::env::temp_dir().join(format!("loyd-parts-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::remove_file(dir.join(FILE));
        assert_eq!(Layout::load(&dir, false).preset, "simple");
        assert!(!Layout::load(&dir, false).lean, "an install from before is never lean");
        // 2.1.50: lean – "Was jetzt?" and the item check; Profi as always; back to Einfach: lean again.
        let mut l = Layout { preset: "simple".into(), lean: true, ..Default::default() };
        // Umbau 4: a new install starts with the set „Einsteiger“ – quest, build, gems, XP bar, item check.
        assert!(l.is_on("quest") && l.is_on(ITEM) && l.is_on("build") && l.is_on("gems") && l.is_on("xp") && l.is_on("boss") && !l.is_on("info") && !l.is_on("map"));
        assert_eq!(l.notes_in(), Some("quest"), "notes and live lines go into \"Was jetzt?\"");
        l.set_on("boss", true);
        assert!(l.is_on("boss"), "a window switched on by hand");
        l.set_preset("pro");
        assert!(l.is_on("build") && l.is_on("info") && l.json()["lean"] == false);
        l.set_preset("simple");
        assert!(!l.is_on("info") && l.json()["lean"] == true);
        let plain = Layout { preset: "simple".into(), ..Default::default() };
        assert!(plain.is_on("info") && plain.is_on("boss"), "Einfach from before: unchanged");
        assert_eq!(Layout::load(&dir, true).preset, "card");
    }

    #[test]
    fn opacity_is_readable_by_default_and_kept_in_range() {
        let mut l = Layout { preset: "pro".into(), ..Default::default() };
        assert_eq!(l.opacity("quest"), 92);
        l.set_opacity("quest", 5);
        assert_eq!(l.opacity("quest"), 40);
        l.set_opacity("map", 250);
        assert_eq!(l.opacity("map"), 100);
    }

    #[test]
    fn notes_go_to_the_first_part_that_is_on() {
        let mut l = Layout { preset: "simple".into(), ..Default::default() };
        assert_eq!(l.notes_in(), Some("info"));
        l.set_on("info", false);
        assert_eq!(l.notes_in(), Some("quest"));
        l.set_on("quest", false);
        l.set_on("boss", false);
        assert_eq!(l.notes_in(), None);
    }

    /// Off the screen (a second monitor gone): not reachable, brought back.
    #[test]
    fn windows_off_the_screen_are_not_reachable() {
        let one = [(0, 0, 1920, 1080)];
        assert!(reachable((40, 160), (326, 300), &one));
        assert!(reachable((1800, 1000), (326, 300), &one), "a corner in sight is enough");
        assert!(!reachable((2100, 200), (326, 300), &one), "on the monitor that is gone");
        assert!(!reachable((1900, 200), (326, 300), &one), "only 20 px left");
        assert!(!reachable((40, -400), (326, 300), &one), "above the screen");
        let two = [(0, 0, 1920, 1080), (1920, 0, 2560, 1440)];
        assert!(reachable((2100, 200), (326, 300), &two));
        for p in PARTS.iter().chain([KNOB].iter()) {
            let (x, y) = home(p, &PARTS, 1366.0, 768.0, 1.0);
            assert!(reachable((x as i32, y as i32), (326, 60), &[(0, 0, 1366, 768)]), "{p} starts in sight on a small screen");
        }
    }

    /// TEST-30 check: a click on a window kept it as "moved by hand" – it no longer
    /// followed the layout. Only a real move is kept.
    #[test]
    fn a_click_is_no_move() {
        assert!(!moved(Some((30, 411)), (30, 411)));
        assert!(!moved(Some((30, 411)), (32, 410)), "a hand that trembles");
        assert!(moved(Some((30, 411)), (150, 491)));
        assert!(moved(None, (30, 411)), "not known before: kept");
    }

    #[test]
    fn labels_are_ours_only() {
        assert_eq!(part_of(&label("quest")), Some("quest"));
        assert_eq!(part_of(&label(KNOB)), Some(KNOB));
        assert_eq!(part_of("loyd-poe2-p-evil"), None);
        assert_eq!(known("map"), Some("map"));
        assert_eq!(known("../x"), None);
    }

    /// 2.1.41 (Loyd: "Dein Build" scrolled all the time): Kompakt / Normal / Groß and a height
    /// pulled at the corner, kept per part; a layout file from before reads as it was.
    #[test]
    fn parts_have_a_size_of_their_own() {
        let old: Layout = serde_json::from_str(r#"{"preset":"pro","on":{},"places":{},"opacity":{"build":80},"locked":false,"collapsed":false}"#).unwrap();
        assert_eq!((old.size_of("build"), old.opacity("build")), ("normal", 80), "2.1.40's file: as before");
        let mut l = old.clone();
        assert_eq!(l.want("build", 600.0, 1.0), 600.0, "Normal: as its content");
        l.set_size("build", "compact");
        assert_eq!((l.size_of("build"), l.want("build", 600.0, 1.0), l.want("build", 150.0, 1.0)), ("compact", 230.0, 150.0));
        assert_eq!(l.fixed("build", 600.0, 1.0), Some(230.0));
        l.set_size("build", "large");
        assert!(l.keeps("build") && l.fixed("build", 600.0, 1.0).is_none());
        l.set_tall("build", 520.0);
        assert_eq!((l.want("build", 900.0, 1.25), l.keeps("build")), (650.0, true), "pulled: that height at the zoom");
        l.set_tall("quest", 5.0);
        assert_eq!(l.tall["quest"], TALL_MIN, "kept in range");
        l.set_size("build", "normal");
        assert!(!l.tall.contains_key("build") && l.size_of("build") == "normal", "a size picked: the pulled height goes");
        // TEST-41: moved by hand, pulled, Kompakt, then Normal: the content's height again (not the
        // compact or pulled one); at its home place the layout's room decides (None).
        let mut m = old.clone();
        m.places.insert("build".into(), (100, 100));
        m.set_tall("build", 900.0);
        assert_eq!(m.own_height("build", 400.0, 1.0), Some(900.0), "pulled");
        m.set_size("build", "compact");
        assert_eq!(m.own_height("build", 400.0, 1.0), Some(230.0), "Kompakt");
        m.set_size("build", "normal");
        assert_eq!(m.own_height("build", 400.0, 1.0), Some(400.0), "Normal: as its content again");
        assert!(m.json()["tall"].get("build").is_none(), "the menu marks Normal again (pulled = none marked)");
        assert_eq!(old.own_height("build", 400.0, 1.0), None, "at home: the layout's room");
        l.set_size("nope", "large");
        l.set_size("build", "giant");
        assert!(!l.size.contains_key("nope") && l.size_of("build") == "normal");
        let j = l.json();
        assert_eq!(j["size"]["build"], "normal");
        assert_eq!(j["tall"]["quest"], TALL_MIN);
        // Pulling: from the window's top to the pointer, in range.
        assert_eq!(pulled_height(100.0, 600.0, 1.0, 1000.0), 500.0);
        assert_eq!(pulled_height(100.0, 120.0, 1.0, 1000.0), TALL_MIN);
        assert_eq!(pulled_height(100.0, 3000.0, 1.0, 800.0), 800.0, "never taller than the screen allows");
        // TEST-41: while pulling a golden frame follows at once (the page), the window changes
        // at most twice per pull (the resize leak, 2.1.37e).
        assert_eq!(pull_js(Some((300.2, 512.4))), "window.__pull && window.__pull(512, 300)");
        assert_eq!(pull_js(None), "window.__pull && window.__pull(null)");
        assert!(PULL_FRAME <= std::time::Duration::from_millis(20));
        let src = include_str!("parts.rs");
        let pull = &src[src.find("let mut shown = (f64::NAN, f64::NAN);").unwrap()..src.find("let _ = w.eval(&pull_js(None));").unwrap()];
        assert_eq!(pull.matches("w.set_size(").count(), 2, "taller once while pulling, the new height when let go");
        let page = include_str!("page.html");
        assert!(page.contains("window.__pull = (h, w) =>") && page.contains("id=\"pullFrame\""));
        // TEST-41: the scroll bar can be grabbed, dragged and clicked (pages) – it never moves the window.
        let bar = page.find("if (e.clientX >= document.documentElement.clientWidth) return;").expect("the bar is not the window");
        assert!(bar < page.rfind("call(\"/poe2/drag\");").unwrap());
        let page = include_str!("page.html");
        assert!(page.contains("call(\"/poe2/partresize\")") && page.contains("size-compact") && page.contains("data-wayfold"));
        // TEST-41: ▲/▼ scroll and never move the window; ▼ sits left of the corner to pull.
        let arrows = page.find("if (e.target.closest(\".moreInd\"))").expect("arrows handled");
        assert!(arrows < page.find("call(\"/poe2/drag\");\n});").unwrap_or(usize::MAX) && arrows < page.find("e.target.closest(\"#rgrip\")").unwrap());
        assert!(page.contains("$(\"moreDown\").style.right"));
        // TEST-41 (pulled small, nothing scrolled): a window shorter than its content scrolls –
        // wheel, ▲/▼ and the bar come with the class "scrolls" –, checked after every resize.
        assert!(page.contains("const tooSmall = !!PART && h > innerHeight + 4;"));
        assert!(page.contains("const scrolls = h > max || (tooSmall && (own || Date.now() - smallSince > 600));"));
        assert!(page.contains("addEventListener(\"resize\", () => { if (s) { reportSize(); reportHits();"));
        assert!(page.contains("html.scrolls { overflow-y: auto; }") && page.contains("html.scrolls::-webkit-scrollbar { width: 0; height: 0; }") && page.contains("html.scrolls body::-webkit-scrollbar { width: 0; height: 0; }") && page.contains("{ scrollbar-width: none; }"));
        let panel = include_str!("../panel.html");
        assert!(panel.contains("/poe2/layout?do=size&v=") && panel.matches("sz: { compact:").count() == 3);
    }
}

#[cfg(test)]
mod umbau_tests {
    use super::*;

    /// Umbau: let go near a screen edge or another overlay, it snaps; far away it stays.
    #[test]
    fn overlays_snap_to_edges_and_each_other() {
        let screen = [(0, 0, 1920, 1080)];
        assert_eq!(snap((9, 500, 290, 200), &[], &screen), (0, 500), "to the left edge");
        assert_eq!(snap((1620, 875, 290, 200), &[], &screen), (1630, 880), "to the right and bottom edges");
        assert_eq!(snap((400, 400, 290, 200), &[], &screen), (400, 400), "far from all: stays");
        let other = [(100, 100, 290, 300)];
        assert_eq!(snap((395, 108, 290, 200), &other, &screen), (390, 100), "beside it, tops in line");
        assert_eq!(snap((104, 410, 290, 200), &other, &screen), (100, 400), "below it, lefts in line");
        // On a second screen right of the first.
        assert_eq!(snap((1925, 3, 290, 200), &[], &[(0, 0, 1920, 1080), (1920, 0, 1920, 1080)]), (1920, 0));
    }

    /// Umbau: profiles keep a whole layout each; a new one starts as a copy; switching back brings it again.
    #[test]
    fn profiles_keep_a_layout_each() {
        let mut ps = Profiles { active: "campaign".into(), ..Default::default() };
        let mut l = Layout { preset: "pro".into(), ..Default::default() };
        l.set_on("build", false);
        assert!(ps.switch(&mut l, "stream"));
        assert!(!l.is_on("build"), "a new profile: the layout as it was");
        l.set_on("build", true);
        l.places.insert("quest".into(), (5, 6));
        assert!(ps.switch(&mut l, "campaign"));
        assert!(!l.is_on("build") && !l.places.contains_key("quest"), "campaign as left");
        assert!(ps.switch(&mut l, "stream"));
        assert!(l.is_on("build") && l.places["quest"] == (5, 6), "stream as left");
        assert!(!ps.switch(&mut l, "stream") && !ps.switch(&mut l, "nope"));
    }

    /// Umbau: the edit mode moves windows even when locked; outside it the lock holds.
    #[test]
    fn the_edit_mode_moves_even_when_locked() {
        let mut l = Layout { locked: true, ..Default::default() };
        assert!(!movable(&l));
        l.locked = false;
        assert!(!movable(&l), "not locked, not editing: fixed all the same");
        l.edit = true;
        assert!(movable(&l));
        let text = serde_json::to_string(&l).unwrap();
        assert!(!text.contains("\"edit\""), "never kept: {text}");
        assert_eq!(l.json()["edit"], true);
    }

    /// Umbau: the one card becomes single overlays once, with the same boxes on; the Baukasten stays.
    #[test]
    fn the_card_becomes_single_overlays_once() {
        let mut l = Layout { preset: "card".into(), collapsed: true, ..Default::default() };
        assert!(from_card(&mut l, &["times", "buttons"]));
        assert!(l.windows() && !l.collapsed && l.from_card);
        for p in ["info", "quest", "boss", "build", "keys", ITEM] {
            assert!(l.is_on(p), "{p} on as on the card");
        }
        for p in ["times", "bar", "map", "gear"] {
            assert!(!l.is_on(p), "{p} off as on the card");
        }
        assert!(!from_card(&mut l, &[]), "once");
        assert!(l.card_note && l.json()["cardNote"] == true, "told once");
        undo_card(&mut l);
        assert!(l.preset == "card" && !l.windows() && !l.card_note);
        assert!(!from_card(&mut l, &[]), "„Rückgängig“ stays: never made single again");
        let mut pro = Layout { preset: "pro".into(), ..Default::default() };
        assert!(!from_card(&mut pro, &[]) && pro.preset == "pro" && !pro.from_card, "a Baukasten player keeps his");
        // The card's see-through and its tip line come along.
        let mut c = Layout { preset: "card".into(), ..Default::default() };
        assert!(from_card_with(&mut c, &["tips"], Some(70)));
        assert!(c.opacity("quest") == 70 && c.hide["notes"] == vec!["tip".to_string()]);
        // The one card picked by hand later stays the card.
        let mut d = Layout { preset: "pro".into(), ..Default::default() };
        d.set_preset("card");
        assert!(!from_card(&mut d, &[]) && d.preset == "card");
    }
}

#[cfg(test)]
mod hub_tests {
    use super::*;
    /// Umbau: the main window loads the hub; the hub's library calls carry the page's token and use the
    /// same switches as the library in the game; the knob and Alt+E open the library.
    #[test]
    fn the_hub_and_the_library_are_wired() {
        let games = include_str!("../games.rs");
        assert!(games.contains("format!(\"http://127.0.0.1:{port}/hub\")"));
        let hub = include_str!("../hub.html");
        assert!(hub.contains("__LOYD_TOKEN__") && hub.contains("/poe2/layout?") && hub.contains("/panel/state?mode=library"));
        let panel = include_str!("../panel.html");
        assert!(panel.contains("mode === \"library\"") && panel.contains("/poe2/layout?do=edit&on="));
        let m = include_str!("mod.rs");
        // Umbau 2: the knob, its right click and Alt+E open the overlay controls at the right edge.
        assert!(m.matches("open(Some(\"/control\"));").count() >= 2 && !m.contains("open(Some(\"/panel?mode=library\"));"));
        assert_eq!(super::super::keys::Action::Library.default_label(), "Alt+E");
    }

    /// Umbau 2 (Loyd: „der echte Umbau“, Vorlage spiel-020s): the controls – narrow, at the right edge, every overlay
    /// by group as a switch, size, see-through, UI size 1–5, „Hauptfenster öffnen“ and „Fertig“; opened, the edit
    /// mode starts, „Fertig“ or Esc ends it. Three languages.
    #[test]
    fn the_controls_at_the_right_edge() {
        let c = include_str!("../control.html");
        for p in PARTS.iter().chain([ITEM].iter()) {
            assert!(c.contains(&format!("\"{p}\"")), "{p} in a group");
        }
        assert!(c.contains("call(\"/poe2/layout?do=edit&on=1\").then(load);") && c.contains("await call(\"/poe2/layout?do=edit&on=0\");"));
        assert!(c.contains("e.key === \"Escape\"") && c.contains("/poe2/openapp") && c.contains("const STEPS = [0.8, 0.9, 1, 1.15, 1.3];"));
        assert_eq!(c.matches("app: \"").count(), 3, "DE/EN/FR");
        let m = include_str!("mod.rs");
        assert!(m.contains("let controls = p.starts_with(\"/control\");") && m.contains("fn dock_right(") && m.contains("fn controls_done("));
        // Spieltest k: Alt+E closes it too; the knob's right click opens and closes it.
        assert!(c.contains("e.altKey && e.code === \"KeyE\"") && m.contains("if controls_open() {\n                controls_done(app);"));
        let srv = include_str!("server.rs");
        assert!(srv.contains("\"/control\" =>") && srv.contains("\"/stage\" =>") && srv.contains("\"/poe2/neo.css\" =>"));
    }

    /// Umbau 2 (Vorlage spiel-114s): the stage over the game – a grid while editing, an overlay's ⚙ dims the game and
    /// shows its settings with a live preview; a click beside closes it. The header of each overlay: ⚙, pin, ↺, ×.
    #[test]
    fn the_stage_the_gear_and_the_header() {
        let mut l = Layout::default();
        assert!(!l.json()["gear"].is_string());
        l.gear = Some("build".into());
        l.pinned.insert("quest".into());
        l.edit = true;
        assert_eq!(l.json()["gear"], "build");
        assert!(movable_part(&l, "build") && !movable_part(&l, "quest"), "pinned stays");
        let text = serde_json::to_string(&l).unwrap();
        assert!(!text.contains("\"gear\"") && text.contains("\"pinned\""), "⚙ never kept, pinned kept: {text}");
        let st = include_str!("../stage.html");
        assert!(st.contains("$(\"dim\").onclick = close;") && st.contains("&preview=1") && st.contains("background-size: 14px 14px"));
        let page = include_str!("page.html");
        for b in ["gear", "pin", "reset", "x"] {
            assert!(page.contains(&format!("data-eh=\"{b}\"")), "{b}");
        }
        assert!(page.contains("const NEOON = true;"), "every overlay in the new look");
        let src = include_str!("parts.rs");
        assert!(src.contains("stage(app, port, all && lay.windows() && lay.edit && !in_menu, lay.gear.is_some());"));
    }

    /// Umbau 2, Schritt 2 (Loyd's corrections): compact overlays (the how behind ⓘ, icon buttons), calm switches,
    /// one font everywhere, the greeting with the character's name, the overlay editor with the grid and the layout code.
    #[test]
    fn step_two_compact_one_font_editor() {
        let page = include_str!("page.html");
        assert!(page.contains("data-ascinfo=\"1\"") && page.contains("const bl = (x) => (NEOON ? \"\" : esc(x));"));
        for (name, src) in [("page", page), ("hub", include_str!("../hub.html")), ("panel", include_str!("../panel.html")), ("settings", include_str!("../settings.html")), ("item", include_str!("item.html")), ("start", include_str!("../start.html"))] {
            assert!(!src.contains("\"Cormorant Garamond\", serif") && !src.contains("\"Cormorant Garamond\", Georgia, serif"), "{name}: one font");
        }
        let c = include_str!("../control.html");
        assert!(c.contains("background: transparent; color: var(--n-mute);"), "switches dark unless on");
        let hub = include_str!("../hub.html");
        assert!(hub.contains("function greeting()") && hub.contains("st.character") && hub.contains("function newsLine()"));
        // 2.3.0: the line „Neu in … – ansehen“ leads to „Neuigkeiten“ – the notes are there, whole.
        assert!(hub.contains("data-nav=\"news\"") && hub.contains("+ whatsNew(t, true) +") && hub.contains(".whatsnew.full p { max-height: none;"));
        assert!(hub.contains("function editor(t)") && hub.contains("\"LOYD1-\"") && hub.contains("do=place&v="));
        let srv = include_str!("server.rs");
        assert!(srv.contains("Some(\"place\") =>") && srv.contains("v[\"character\"]"));
    }

    /// Umbau 2, Teil C: the XP light (always on in Einfach and Profi, at the bottom beside the skill bar), the gems'
    /// search text (clipboard only), the Spickzettel (own pictures from the main window) and the stopwatch (its own
    /// key), the act's end against the best time.
    #[test]
    fn part_c_tools_are_wired() {
        assert!(preset_parts("simple").contains(&"xp") && preset_parts("pro").contains(&"xp"));
        // Spieltest i: below the character, between the flasks and the skills, above the XP bar.
        let (x, y) = home("xp", &["xp"], 1920.0, 1080.0, 1.0);
        assert!(x > 578.0 && x + 290.0 < 1391.0 && y > 907.0 && y < 1047.0, "below the character: {x},{y}");
        let page = include_str!("page.html");
        assert!(page.contains("function drawTools()") && page.contains("data-gemcopy") && page.contains("navigator.clipboard.writeText(b.dataset.gemcopy)"));
        assert!(!page.contains("send_copy") && !page.contains("SendInput"), "never typed into the game");
        let hub = include_str!("../hub.html");
        assert!(hub.contains("function cheatPage()") && hub.contains("/poe2/cheat/add?t=${TOKEN}"));
        assert!(include_str!("../settings.html").contains("[\"watch\", \"\", \"loyd.poe2Keys.watch\""));
        assert_eq!(super::super::keys::Action::from_name("watch"), Some(super::super::keys::Action::Watch));
        assert!(include_str!("mod.rs").contains("self.push_note(tools::best_line(&lang, act, done.ms - before), \"milestone\", 8_000, now);"));
    }

    /// Umbau 2 (Loyd: „bei mir lagen sie auf dem Desktop“): the overlays only while PoE2 runs. The main window is a
    /// normal Windows window.
    #[test]
    fn never_on_the_desktop_and_a_normal_main_window() {
        let m = include_str!("mod.rs");
        // Umbau, Teil C: the one exception is the Vorführ-Modus Loyd switches on himself (only in memory, never kept).
        assert!(m.contains("let all = demo::on() || (by_hand || auto) && front && running;"));
        let g = include_str!("../games.rs");
        assert!(g.contains(".decorations(true)") && g.contains(".resizable(true)") && g.contains(".maximizable(true)"));
        let hub = include_str!("../hub.html");
        assert!(hub.contains("e.ctrlKey && (e.key === \"k\"") && hub.contains("class=\"mini\"") && !hub.contains("/start/size?"));
    }
}

#[cfg(test)]
mod decisions_tests {
    /// Umbau (Loyd's decisions 19.12.): PoE2 already running at the start – a note, no main window; in three languages.
    #[test]
    fn a_short_note_when_the_game_already_runs() {
        assert_eq!(super::super::hello_text("de"), "loyd.gg läuft – Alt+E für deine Overlays");
        assert!(super::super::hello_text("en").contains("Alt+E") && super::super::hello_text("fr").contains("Alt+E"));
        let games = include_str!("../games.rs");
        assert!(games.contains("if std::mem::take(&mut first_look) && seen.iter().any(|(_, r, _)| *r) {"));
        // Umbau 2 (Loyd, 19.12.: „wie bei der Vorlage schon beim Start offen“): the main window also with a game running.
        assert!(crate::loyd::games::start_shown(Some("poe2"), false, true));
    }
}

#[cfg(test)]
mod notes_tests {
    use super::*;

    /// Umbau: notes and tips as an overlay of their own – on in Profi, they go there; off, as before.
    #[test]
    fn notes_have_an_overlay_of_their_own() {
        let mut l = Layout { preset: "pro".into(), ..Default::default() };
        assert!(l.is_on("notes") && l.notes_in() == Some("notes"));
        l.set_on("notes", false);
        assert_eq!(l.notes_in(), Some("info"), "off: into the first one on, as before");
        let s = Layout { preset: "simple".into(), ..Default::default() };
        assert!(!s.is_on("notes"));
        let page = include_str!("page.html");
        assert!(page.contains("(PART === \"notes\" && el.id === \"tip\")"), "the tip line too");
    }
}

#[cfg(test)]
mod subs_tests {
    use super::*;

    /// Umbau: „Was zeigen“ – a line hidden and shown again; only the known lines; every line is on the page.
    #[test]
    fn lines_of_an_overlay_can_be_hidden() {
        let mut l = Layout::default();
        l.set_sub("quest", "xp", false);
        l.set_sub("quest", "nope", false);
        assert_eq!(l.hide["quest"], vec!["xp".to_string()]);
        l.set_sub("quest", "xp", true);
        assert!(l.hide.is_empty());
        let page = include_str!("page.html");
        for (p, list) in SUBS {
            assert!(PARTS.contains(&p), "{p}");
            for id in list {
                assert!(page.contains(&format!("id=\"{id}\"")) || page.contains(&format!("class=\"{id}")) || page.contains(&format!("\"{id}\"]")), "{p}: {id} on the page");
            }
        }
        assert!(page.contains("classList.toggle(\"uhide\""));
    }
}

#[cfg(test)]
mod close_tests {
    use super::*;

    /// Umbau: switched off – closed (no memory); nothing to show right now – hidden; the knob stays.
    #[test]
    fn switched_off_overlays_are_closed() {
        let mut l = Layout { preset: "pro".into(), ..Default::default() };
        assert!(!closes(&l, "boss"), "on, maybe no boss now: only hidden");
        l.set_on("boss", false);
        assert!(closes(&l, "boss"));
        assert!(!closes(&l, KNOB));
        let card = Layout { preset: "card".into(), ..Default::default() };
        assert!(closes(&card, "quest"), "the one card: no part windows at all");
        assert!(include_str!("parts.rs").contains("} else if closes(&lay, part) {\n                    // Umbau"));
    }
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    /// Umbau (Stream-Profil): left out of captures per profile – kept with the profile's layout, sent to the page.
    #[test]
    fn the_stream_profile_keeps_overlays_out_of_captures() {
        let mut ps = Profiles { active: "campaign".into(), ..Default::default() };
        let mut l = Layout { preset: "pro".into(), ..Default::default() };
        assert!(ps.switch(&mut l, "stream"));
        l.capture_hidden = true;
        assert_eq!(l.json()["captureHidden"], true);
        assert!(ps.switch(&mut l, "campaign") && !l.capture_hidden, "the campaign shows in captures");
        assert!(ps.switch(&mut l, "stream") && l.capture_hidden, "the stream profile keeps it");
        let src = include_str!("parts.rs");
        assert!(src.contains("SetWindowDisplayAffinity(HWND(h.0), if hide { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE })"));
    }
}

#[cfg(test)]
mod sync_tests {
    /// Umbau (Loyd: „im Hauptfenster gleiche Einstellungen wie im Spiel, immer synchron“): both pages name every
    /// line of every overlay (`SUBS`) in all three languages, and both use the same calls.
    #[test]
    fn hub_and_library_offer_the_same_settings() {
        let panel = include_str!("../panel.html");
        let hub = include_str!("../hub.html");
        for page in [panel, hub] {
            let tables: Vec<&str> = page.match_indices("subN: {").map(|(i, _)| &page[i..i + page[i..].find('}').unwrap()]).collect();
            assert_eq!(tables.len(), 3, "de, en, fr");
            for t in &tables {
                for (_, list) in super::SUBS {
                    for id in list {
                        assert!(t.contains(&format!("{id}: \"")), "{id} named");
                    }
                }
            }
            assert!(page.contains("/poe2/partkey?v=") && page.contains("do=sub&v="));
        }
    }
}

#[cfg(test)]
mod umbau3_tests {
    use super::*;

    /// Loyd, 19.12.: „Größer ziehen/Verschieben schiebt die anderen Overlays weg – Gebiets-Guide, Zeiten und Endgame
    /// zusammengequetscht“: the first touch keeps every other overlay where it is, as large as it is; a moved one keeps
    /// its own place; one made shorter by the layout keeps that height.
    #[test]
    fn touching_one_keeps_the_others_in_place() {
        let mut l = Layout::default();
        l.set_preset("pro");
        l.places.insert("build".into(), (900, 300));
        let now = [("map", (31, 498), 400.0, 400.0), ("times", (331, 908), 100.0, 152.0), ("build", (1, 1), 300.0, 600.0), ("nope", (5, 5), 10.0, 10.0)];
        assert!(freeze(&mut l, &now, 1.0));
        assert_eq!(l.places["map"], (31, 498));
        assert_eq!(l.places["times"], (331, 908));
        assert_eq!(l.places["build"], (900, 300), "the one moved keeps its own place");
        assert!(!l.places.contains_key("nope"));
        assert!(!l.tall.contains_key("map"), "as tall as its content: it follows its content");
        assert_eq!(l.tall["times"], 100.0, "squeezed by the layout: it keeps that height, nothing else moves");
        assert!(!freeze(&mut l, &now, 1.0), "once: nothing more to keep");
        // The endgame shares the quest's place: it is not kept apart, it follows the quest.
        let mut e = Layout::default();
        e.set_preset("pro");
        freeze(&mut e, &[("quest", (31, 288), 270.0, 270.0), ("endgame", (31, 288), 0.0, 0.0)], 1.0);
        assert!(e.places.contains_key("quest") && !e.places.contains_key("endgame"));
        // The runtime calls it before every move and resize, and the editor's place/box too.
        let src = include_str!("parts.rs");
        let drag = &src[src.find("pub fn drag(").unwrap()..src.find("/// Whether a window was really moved").unwrap()];
        assert!(drag.contains("freeze_now(app, state);") && drag.contains("on_grid(p,"));
        let resize = &src[src.find("pub fn resize(app").unwrap()..src.find("pub fn resize(_app").unwrap()];
        assert!(resize.contains("freeze_now(app, state);"));
        let server = include_str!("server.rs");
        assert_eq!(server.matches("ops.push(super::WindowOp::Parts(\"freeze\"));").count(), 2, "place and box in the editor");
    }

    /// Loyd: „überlappen zwei, nur einen roten Rand zeigen“ – by what each shows; edges touching are no overlap.
    #[test]
    fn overlapping_ones_get_a_red_frame() {
        let r = |p: &str, x, y, w, h| (p.to_string(), (x, y, w, h));
        let o = overlapping(&[r("quest", 0, 0, 300, 300), r("boss", 0, 300, 300, 200), r("map", 250, 400, 300, 300), r("times", 900, 0, 200, 100)]);
        assert_eq!(o, BTreeSet::from(["boss".to_string(), "map".to_string()]));
        let page = include_str!("page.html");
        assert!(page.contains("body.editing.overlap .card { outline: 2px solid #e5484d !important; }"));
        assert!(page.contains("document.body.classList.toggle(\"overlap\", editing && (s.overlap || []).includes(PART));"));
    }

    /// Loyd: „die Ecke ändert nur die Höhe“ – the corner width and height, the edges one each; in range per overlay.
    #[test]
    fn width_and_height_at_the_corner() {
        let mut l = Layout::default();
        assert_eq!(l.width("build"), WIDTH);
        l.set_wide("build", 5000.0);
        assert_eq!(l.width("build"), 640.0);
        l.set_wide("build", 10.0);
        assert_eq!(l.width("build"), wide_min("build"));
        l.set_wide("xp", 800.0);
        assert_eq!(l.width("xp"), 800.0);
        l.set_wide("nope", 300.0);
        assert!(!l.wide.contains_key("nope"));
        assert_eq!(l.json()["wide"]["build"], wide_min("build"));
        assert_eq!(pulled_width(100.0, 520.0, 1.0, "build"), 420.0);
        assert_eq!(pulled_width(100.0, 2000.0, 1.0, "build"), 640.0);
        assert_eq!(pulled_width(100.0, 120.0, 1.3, "build"), wide_min("build") * 1.3);
        // Kept with the profile's other sizes; ↺ and „Anordnung zurücksetzen“ forget it.
        let src = include_str!("parts.rs");
        assert!(src.contains("s.x.layout.wide.remove(part);") && src.contains("s.x.layout.wide.clear();"));
        let page = include_str!("page.html");
        for s in ["call(\"/poe2/partresize?axis=w\")", "call(\"/poe2/partresize?axis=h\")", "body.part .card { padding: 9px 10px 10px; width: var(--cw, 264px); }", "cursor: nwse-resize"] {
            assert!(page.contains(s), "{s}");
        }
    }

    /// The grid the stage shows (14 px), in physical px.
    #[test]
    fn moved_ones_snap_to_the_grid() {
        assert_eq!(on_grid((20, 34), 1.0), (14, 28));
        assert_eq!(on_grid((100, 100), 1.5), (105, 105));
    }

    /// Loyd: „Griff erst nach kurzem Drüberfahren (ca. 0,4 s), angeheftet keiner, alle anderen Klicks gehen durch“;
    /// the header's buttons large enough on 2560×1440 (24 px or more at UI size 3), the shared place and empty ones in the
    /// edit mode.
    #[test]
    fn the_handle_the_header_and_the_examples() {
        let page = include_str!("page.html");
        assert!(page.contains("const GRIP_MS = 400;"));
        assert!(page.contains("!l.edit && !(l.pinned || []).includes(PART)"), "never pinned, never in the edit mode");
        assert!(page.contains("call(\"/poe2/drag?free=1\")"));
        let w: f64 = page.split(".ehead button { width: ").nth(1).unwrap().split("px").next().unwrap().parse().unwrap();
        assert!(w >= 24.0, "{w} px, at least 24");
        for lang in ["de", "en", "fr"] {
            let block = page.split(&format!("\n  {lang}: {{ ex: ")).nth(1).unwrap_or_else(|| panic!("{lang}"));
            assert!(block.contains("share: ") && block.contains("boss: "), "{lang}");
        }
        let server = include_str!("server.rs");
        assert!(server.contains("Some(p) if param(\"free\").as_deref() == Some(\"1\") => super::WindowOp::PartFree(p),"));
        let mut l = Layout::default();
        l.set_preset("pro");
        assert!(!shares_place(&l), "outside the edit mode: one place");
        l.edit = true;
        assert!(shares_place(&l), "editing: the endgame apart");
        l.places.insert("endgame".into(), (1, 1));
        assert!(!shares_place(&l));
        // Teil C: the Vorführ-Modus shows both at once – the endgame beside, as in the edit mode.
        let mut d = Layout::default();
        d.set_preset("pro");
        assert!(apart(&d, true) && !apart(&d, false));
        // 2.3.0: sharing a place, in the edit mode and the Vorführ-Modus only the one that fits now shows (`twin`).
        let mut t = Layout::default();
        t.set_preset("pro");
        t.places.insert("quest".into(), (10, 10));
        t.places.insert("endgame".into(), (10, 10));
        assert!(twin(&t, "endgame") && !twin(&t, "quest"));
        t.edit = true;
        let campaign = |q: &str| q != "endgame";
        let endgame = |q: &str| q == "endgame";
        assert!(shows(&t, "quest", false, &campaign) && !shows(&t, "endgame", false, &campaign), "edit mode in the campaign");
        assert!(!shows(&t, "quest", false, &endgame) && shows(&t, "endgame", false, &endgame), "edit mode in a map");
        assert!(shows(&t, "quest", true, &endgame) && !shows(&t, "endgame", true, &endgame), "Vorführ-Modus: the campaign one");
        t.places.insert("endgame".into(), (400, 10));
        assert!(!twin(&t, "endgame"), "apart: both show");
    }
}

/// Loyds Spieltest des Umbaus (19.12., abends): „ein Overlay = eine Aufgabe“ – die Gemmen eigen, schmale Kästen ohne
/// Buchstabensalat, ⓘ klein, die Skizze größer, kurze Hinweise, die Build-Wahl offen, die Filter-Meldung am Rand,
/// eine Seite je Overlay im Hauptfenster, die Daten nur einmal im Programm.
#[cfg(test)]
mod gems_split_tests {
    use super::*;

    const PAGE: &str = include_str!("page.html");
    const HUB: &str = include_str!("../hub.html");

    /// Punkt 1: „Gemmen“ – ein eigenes Overlay; wer „Dein Build“ an hat, verliert nichts (die Gemmen folgen dem Build,
    /// bis man sie selbst schaltet).
    #[test]
    fn gems_are_an_overlay_of_their_own() {
        assert_eq!(PARTS[14], "gems", "after the stopwatch – the keys keep their index");
        assert_eq!(super::super::keys::PART_KEYS[14], "loyd.poe2.key.part.gems");
        let mut l = Layout { preset: "pro".into(), ..Layout::default() };
        assert!(l.is_on("build") && l.is_on("gems"), "Profi: with the build");
        l.set_on("build", false);
        assert!(!l.is_on("gems"), "the build off by hand: the gems follow");
        l.set_on("gems", true);
        assert!(l.is_on("gems") && !l.is_on("build"), "switched by hand: its own");
        let simple = Layout { preset: "simple".into(), ..Layout::default() };
        assert!(!simple.is_on("gems") && !simple.is_on("build"));
        // Its place: in the plan beside the build, a usual height, a narrowest width.
        let on: Vec<&str> = vec!["info", "quest", "boss", "build", "gems"];
        assert_ne!(home("gems", &on, 2560.0, 1440.0, 1.0), home("build", &on, 2560.0, 1440.0, 1.0));
        assert_eq!(usual_height("gems"), 480.0);
        // The page: its own box; the build box without the gems while it is on.
        assert!(PAGE.contains(r#"<section class="box build gemsSec obs-hide" id="gemsSec" hidden data-p="gems"></section>"#));
        assert!(PAGE.contains("function drawGems(t)") && PAGE.contains("drawBuild(t);\n  drawGems(t);"));
        assert!(PAGE.contains("(b.gem && !gemsApart() ? row(") && PAGE.contains("(gemsApart() ? \"\" : planHtml(b, t))"));
        assert!(PAGE.contains("planHtml(b, t, true)"), "the list open in its own overlay, with the copy buttons");
        // Its name in every window, DE/EN/FR.
        for f in [PAGE, HUB, include_str!("../panel.html"), include_str!("../control.html"), include_str!("../stage.html")] {
            assert!(f.contains("gems: \"Gemmen\"") && f.contains("gems: \"Gems\"") && f.contains("gems: \"Gemmes\""));
        }
        assert!(include_str!("../control.html").contains(r#"["build", ["build", "gems", "plan", "gear", "item"]]"#));
        assert!(include_str!("../icons.js").contains("gem: '<path"));
    }

    /// Punkt 2: schmal – nie „K r i s t a l l i n e s“ senkrecht, die Kopfzeile nie nur „D…“.
    #[test]
    fn narrow_boxes_break_between_words() {
        assert_eq!(wide_min("build"), 270.0);
        for p in PARTS {
            assert!(wide_min(p) >= WIDE_MIN && wide_min(p) < wide_max(p), "{p}");
        }
        let mut l = Layout::default();
        l.set_wide("build", 150.0);
        assert_eq!(l.width("build"), 270.0);
        l.wide.insert("gems".into(), 120.0);
        assert_eq!(l.width("gems"), 240.0, "an older, narrower width: the narrowest one");
        // The editor in the main window knows the same narrowest widths.
        let w = &HUB[HUB.find("const WMIN = {").unwrap()..];
        let w = &w[..w.find('}').unwrap()];
        for p in PARTS.iter().filter(|p| wide_min(p) > WIDE_MIN) {
            assert!(w.contains(&format!("{p}: {}", wide_min(p) as i64)), "{p} in WMIN");
        }
        // No break inside a word in the build or gems box; the text never thinner than a few words.
        assert!(!PAGE.contains("overflow-wrap: anywhere"));
        assert!(PAGE.contains(".build .row .tx { flex: 1 1 8em; min-width: 8em; }") && PAGE.contains(".build .row { flex-wrap: wrap; }"));
        assert!(PAGE.contains(".bxh .bt, .ehead .en { min-width: 5em; }"));
    }

    /// Punkt 3: das ⓘ unten im Build-Kasten so klein wie die anderen Symbole – ein Symbol ohne eigene Größe ist nie riesig.
    #[test]
    fn icons_are_small_by_default() {
        assert!(PAGE.contains("svg.ico { width: 1.15em; height: 1.15em; flex: none; }"));
        let neo = include_str!("../neo.css");
        assert!(neo.contains("svg.ico { width: 100%; height: 100%; }") && PAGE.find("<style>").unwrap() > PAGE.find("/poe2/neo.css").unwrap(), "same weight, after neo.css: ours wins");
        assert!(PAGE.contains(".build .bnotei .mini .ico, .build .mini .ico { width: 13px; height: 13px; }"));
        assert!(PAGE.contains(r#"data-bnoteopen="1" data-tip="bnote">${NEOON ? ico("info") : "ⓘ"}</button>"#));
    }

    /// Punkt 5–7: die Hinweise kurz und von selbst weg; ein gewählter Build startet offen; die Filter-Meldung klein am Rand.
    #[test]
    fn short_notes_an_open_build_and_a_small_filter_note() {
        assert!(PAGE.contains("(bfFirst ? 30000 : 10000)") && PAGE.contains("bfTimer = setTimeout("), "„Fertig“ goes by itself");
        assert!(PAGE.contains("<div class=\"bfnew c\">") && PAGE.contains("call(\"/poe2/coach?do=bfNo\"); lastBuild = \"\"; }, 60000)"), "the news card small, once");
        assert!(PAGE.contains("if (b.dataset.bpick) pickedAt = Date.now();") && PAGE.contains("if (!isSimple() && folded(\"build\")) toggleFold(\"build\");"));
        let m = include_str!("mod.rs");
        assert_eq!(m.matches("push_note(text.to_string(), \"toast\", 5_000").count(), 2, "both loot filter notes");
        assert!(!m.contains("Loot-Filter für deinen Build aktualisiert – im Spiel neu laden (Optionen → Spiel → Gegenstandsfilter).\",\n                        };\n                        self.push_note(text.to_string(), \"info\""));
        let (x, y) = super::super::callout_place((0.0, 0.0, 2560.0, 1440.0), 1.0, true);
        assert!(x as f64 + 900.0 <= 2560.0 && x > 1500 && y > 300, "at the right edge");
        let (cx, _) = super::super::callout_place((0.0, 0.0, 2560.0, 1440.0), 1.0, false);
        assert_eq!(cx, 830, "the others in the middle as before");
        let c = include_str!("callout.html");
        assert!(c.contains("#note.toast { max-width: 380px;") && c.contains("document.body.classList.toggle(\"edge\", s.kind === \"toast\");") && c.contains("toast: []"));
    }

    /// Punkt 4: die Aszendenz-Skizze größer, der Start oben, jeder Punkt mit Namen, die späteren mit ihrer Nummer.
    #[test]
    fn the_ascendancy_sketch_is_larger_and_named() {
        use super::super::buildfile::{SKETCH, asc_sketch};
        let fields: super::super::builds::Fields = serde_json::from_str(super::super::builds::BUILT_IN_FIELDS).unwrap();
        let bs = super::super::builds::Builds::parse(super::super::builds::BUILT_IN, &fields).unwrap();
        let b = bs.builds.iter().find(|b| b.slug == "minion-army-infernalist").unwrap();
        let on: BTreeSet<String> = ["AscendancyWitch1Small5"].iter().map(|s| s.to_string()).collect();
        let k = asc_sketch(b, &on, "AscendancyWitch1Small7", "de").unwrap();
        assert_eq!(SKETCH, 240.0);
        assert!(k["w"].as_f64().unwrap() > 150.0 || k["h"].as_f64().unwrap() > 150.0, "larger than before");
        let dots = k["dots"].as_array().unwrap();
        let start = dots.iter().find(|d| d["start"] == true).expect("the start");
        let top = dots.iter().map(|d| d["y"].as_f64().unwrap()).fold(f64::MAX, f64::min);
        let h = k["h"].as_f64().unwrap();
        assert!(start["y"].as_f64().unwrap() <= top + h * 0.1, "the start at the top, as in the game");
        let next = dots.iter().find(|d| d["k"] == "next").unwrap();
        assert_eq!(next["n"], "Kreaturenschaden", "named in German");
        assert!(dots.iter().filter(|d| d["k"] == "plan").all(|d| d["nr"].as_u64().is_some()), "later points numbered");
        let en = asc_sketch(b, &on, "AscendancyWitch1Small7", "en").unwrap();
        assert!(en["dots"].as_array().unwrap().iter().any(|d| d["n"].as_str().is_some_and(|n| !n.is_empty() && n != "Kreaturenschaden")));
        assert!(PAGE.contains("data-askn=") && PAGE.contains("document.addEventListener(\"mouseover\", (e) => {") && PAGE.matches("bSkLater: \"").count() == 3);
    }

    /// Punkt 8: jeder Eintrag der Seitenleiste eine eigene Seite – Erklärung, Vorschau, Schalter, seine Einstellungen.
    #[test]
    fn every_overlay_has_its_own_page() {
        assert!(HUB.contains(r#"["build", [["build", "build", "part"], ["gems", "gem", "part"], ["plan", "check", "part"], ["item", "item", "part"]]]"#));
        assert!(HUB.contains("if (d.kind === \"part\") { go(\"part\", d.nav);"));
        assert!(HUB.contains("page === \"part\" ? partPage(open, t)") && HUB.contains("function partPage(p, t) {"));
        let pp = &HUB[HUB.find("function partPage(p, t) {").unwrap()..HUB.find("const pvFrame").unwrap()];
        for want in ["data-lpart=", "data-lop=", "data-lsz=", "keyRow(p, t)", "showRow(p, lay, t)", "id=\"pvslot\"", "tl[1]"] {
            assert!(pp.contains(want), "{want}");
        }
        assert!(HUB.contains("/poe2?view=overlay&part=${encodeURIComponent(slot.dataset.part)}&preview=1&hub=1"));
        assert_eq!(HUB.matches("gems: [\"").count(), 6, "its tile and its explanation DE/EN/FR");
        assert_eq!(HUB.matches(" pp: { preview: ").count(), 3);
    }

    /// Spieltest o (Loyd: „Overlay-Seiten sehen so leer aus, bei Questlog nicht“): under every overlay's preview what it
    /// shows, when, its keys and tips – in DE/EN/FR, in my words; the preview never empty (the example when it would show
    /// nothing in the game now, with a line saying so) and big in the middle of its box.
    #[test]
    fn every_overlay_page_explains_and_never_looks_empty() {
        let px = &HUB[HUB.find("const PX = {").unwrap()..HUB.find("function partExplain(p) {").unwrap()];
        let langs: Vec<&str> = px.split("\n  en: {").flat_map(|a| a.split("\n  fr: {")).collect();
        assert_eq!(langs.len(), 3);
        for l in &langs {
            for p in PARTS.iter().copied().chain([ITEM]) {
                let at = l.find(&format!("      {p}: [\"")).unwrap_or_else(|| panic!("{p}: its explanation"));
                let line = &l[at..at + l[at..].find('\n').unwrap()];
                assert!(line.matches("\", \"").count() >= 1 && line.contains("\", [\"") && line.contains("\"]]"), "{p}: what, when, tips");
            }
            for k in ["what: ", "when: ", "keys: ", "tips: ", "own: ", "noOwn: ", "panel: "] {
                assert!(l.contains(k), "{k}");
            }
        }
        assert!(!px.contains("Bann") && !px.to_lowercase().contains("questlog"));
        let pp = &HUB[HUB.find("function partPage(p, t) {").unwrap()..HUB.find("const pvFrame").unwrap()];
        assert!(pp.matches("partExplain(p)").count() == 2, "under the preview, and for the item check without one");
        let page = include_str!("page.html");
        assert!(page.contains("if (pvWhy) text = await (await fetch(\"/poe2/state?example=1\""));
        assert!(page.contains("if (!r.gameRunning) return \"game\";") && page.contains("(r.partsEmpty || []).includes(PART)"));
        assert!(page.contains("const k = Math.max(Math.min(wide, 1 / z), Math.min(2.2, wide, room / r.height));") && page.contains("body.pvx { display: flex;"));
        assert_eq!(page.matches("    w: { egplan: ").count(), 3, "the example's line DE/EN/FR");
        let server = include_str!("server.rs");
        assert!(server.contains("s.x.example_all = true;\n                let v = s.showcase_state(now, now);\n                s.x.example_all = false;"));
    }

    /// Punkt 9: die Daten der Handelsseite und builds.json nur einmal im Programm.
    #[test]
    fn data_is_built_in_once() {
        let data = include_str!("data.rs");
        assert!(data.contains("pub static TRADE_STATS: &str = include_str!(") && data.contains("pub static TRADE_STATIC: &str = include_str!("));
        assert!(include_str!("builds.rs").contains("pub static BUILT_IN: &str = include_str!("));
        for (f, src) in [("price.rs", include_str!("price.rs")), ("waystone.rs", include_str!("waystone.rs")), ("craft.rs", include_str!("craft.rs")), ("items.rs", include_str!("items.rs")), ("filter.rs", include_str!("filter.rs"))] {
            let prod = src.split("#[cfg(test)]").next().unwrap();
            assert!(!prod.contains("trade-stats.json\")") && !prod.contains("trade-static.json\")"), "{f}: its own copy");
        }
    }
}

/// Loyds Entscheidung (19.12., nachts): alle 6 Teilungen, fertige Sets, eine kleine Startauswahl für neue Nutzer.
#[cfg(test)]
mod split_all_tests {
    use super::*;

    const PAGE: &str = include_str!("page.html");
    const HUB: &str = include_str!("../hub.html");
    const CONTROL: &str = include_str!("../control.html");

    /// „Niemand verliert etwas“: wer ein Overlay an hat, bekommt seine neuen Teile mit – bis er sie selbst schaltet.
    #[test]
    fn new_parts_follow_their_overlay() {
        let mut l = Layout { preset: "pro".into(), ..Layout::default() };
        for (p, from) in FOLLOWS {
            assert!(PARTS.contains(&p) && PARTS.contains(&from), "{p}");
            assert_eq!(l.is_on(p), l.is_on(from), "{p} follows {from}");
        }
        l.set_on("quest", false);
        assert!(!l.is_on("miss"));
        l.set_on("miss", true);
        assert!(l.is_on("miss") && !l.is_on("quest"), "switched by hand: its own");
        // Each new one: its key, its narrowest width, its height, its place in the plan or its own.
        for p in ["plan", "miss", "egplan", "lex", "race"] {
            let i = PARTS.iter().position(|x| *x == p).unwrap();
            assert_eq!(super::super::keys::PART_KEYS[i], format!("loyd.poe2.key.part.{p}"));
            assert!(wide_min(p) >= WIDE_MIN && usual_height(p) >= 50.0, "{p}");
            let (x, y) = home(p, &PARTS, 2560.0, 1440.0, 1.0);
            assert!(x >= 0.0 && y >= 0.0, "{p} has a start place");
        }
        // Only where they fit: the endgame plan in maps, „Nicht verpassen“ and the race in the campaign.
        // (Umbau, Teil D: the rules are `fits` now, „Nur wenn passend“ by default for these.)
        let camp = Place::default();
        let eg = Place { endgame: true, ..Place::default() };
        for p in ["miss", "race", "quest", "map"] {
            assert!(fits(p, camp) && !fits(p, eg) && Layout::default().fits_only(p), "{p}");
        }
        assert!(fits("egplan", eg) && !fits("egplan", camp) && Layout::default().fits_only("egplan"));
    }

    /// Update 2.2.0 → 2.3.0 (Loyd, 20.12.: „Einstellungen, Build, Fortschritt, Overlay-Plätze bleiben erhalten;
    /// Bestandsnutzer behalten ihre Overlays“): the layout file as 2.2.0 wrote it reads with everything kept, the new
    /// overlays follow the one they came out of, no set is picked for them; 2.2.0's lean „Einfach“ stays lean.
    #[test]
    fn a_layout_from_2_2_0_keeps_everything() {
        let old = r#"{"preset":"pro","on":{"boss":false,"times":true},"places":{"quest":[120,180],"build":[1480,260]},"opacity":{"quest":70},"locked":true,"collapsed":false,"size":{"build":"large"},"tall":{"build":620.0},"lean":false}"#;
        let l: Layout = serde_json::from_str(old).unwrap();
        assert_eq!(l.places.get("quest"), Some(&(120, 180)));
        assert_eq!(l.places.get("build"), Some(&(1480, 260)));
        assert_eq!(l.opacity("quest"), 70);
        assert_eq!(l.size_of("build"), "large");
        assert_eq!(l.tall.get("build"), Some(&620.0));
        assert!(l.locked && l.windows() && !l.is_lean());
        assert!(!l.is_on("boss") && l.is_on("times") && l.is_on("quest") && l.is_on("build"));
        for (p, from) in FOLLOWS {
            assert_eq!(l.is_on(p), l.is_on(from), "{p} follows {from}");
        }
        assert!(l.is_on("gems") && l.is_on("plan") && l.is_on("race") && l.is_on("miss"));
        assert!(l.json()["set"].is_null(), "a player from before has no set picked");
        let lean: Layout = serde_json::from_str(r#"{"preset":"simple","on":{},"places":{},"opacity":{},"locked":false,"collapsed":false,"size":{},"tall":{},"lean":true}"#).unwrap();
        assert!(lean.is_lean());
        for p in PARTS {
            assert_eq!(lean.is_on(p), super::super::lean::PARTS.contains(&p), "{p}");
        }
    }

    /// Update 2.2.0 → 2.3.0: the new overlays start at their home places, which know nothing of the ones the player
    /// moved – one that would lie over a moved one takes the nearest free spot on the grid and keeps it.
    #[test]
    fn a_new_overlay_never_lands_on_a_moved_one() {
        let screen = (0, 0, 1920, 1080);
        let moved = [(20, 100, 300, 400)];
        assert_eq!(free_spot((400, 100), (300, 200), &moved, screen, 14), Some((400, 100)), "free: where it is");
        let at = free_spot((40, 150), (300, 200), &moved, screen, 14).unwrap();
        assert!(!hits((at.0, at.1, 300, 200), moved[0]), "{at:?}");
        assert!(at.0 >= 0 && at.1 >= 0 && at.0 + 300 <= 1920 && at.1 + 200 <= 1080, "on the screen");
        assert!((at.0 - 40).abs() <= 14 * 25 && (at.1 - 150).abs() <= 14 * 25, "near its home: {at:?}");
        let two = [(20, 100, 300, 400), (330, 100, 300, 400)];
        let b = free_spot((40, 150), (300, 200), &two, screen, 14).unwrap();
        assert!(two.iter().all(|r| !hits((b.0, b.1, 300, 200), *r)), "{b:?}");
        assert!(!hits((320, 100, 10, 10), moved[0]), "edges touching are no overlap");
        assert_eq!(free_spot((5, 5), (300, 200), &[(0, 0, 1920, 1080)], screen, 14), None, "nothing free");
        // Not over the middle of the game while there is room beside it.
        let middle = (576, 0, 768, 1080);
        let full_left = [(0, 0, 576, 1080)];
        let c = free_spot((100, 100), (300, 200), &[full_left[0], middle], screen, 14).unwrap();
        assert!(c.0 >= 576 + 768, "to the right of the middle: {c:?}");
        let src = include_str!("parts.rs").replace("\r\n", "\n");
        assert!(src.contains(concat!("if let Some(at) = free_spot(start, (r.2, r.3), &taken,", " screen, step) {")), "relayout: the nearest free spot");
        assert!(src.contains(concat!("st.x.layout.places.insert(p.to_string(),", " *at);")), "kept: nothing moves by itself afterwards");
        assert!(src.contains(concat!("st.x.layout.room.insert(p.to_string(),", " *room);")), "its height too: it never grows over the next one");
        assert!(src.contains(concat!("let _one = RELAYOUT", ".lock();")), "one at a time");
        assert!(src.contains(concat!("if near.iter().any(|o| hits(me_r,", " *o)) {")), "the magnet: let go over another – the nearest free spot");
    }

    /// Die fertigen Sets: ein Klick schaltet die Overlays, Plätze und Größen bleiben.
    #[test]
    fn sets_switch_overlays_and_keep_places() {
        let mut l = Layout { preset: "pro".into(), ..Layout::default() };
        l.places.insert("build".into(), (100, 200));
        l.wide.insert("build".into(), 400.0);
        l.tall.insert("quest".into(), 500.0);
        assert!(l.apply_set("beginner"));
        assert_eq!(l.set_now(), Some("beginner"));
        for p in PARTS.iter().chain([ITEM].iter()) {
            assert_eq!(l.is_on(p), SET_BEGINNER.contains(p), "{p}");
        }
        assert_eq!(l.places["build"], (100, 200));
        assert_eq!(l.wide["build"], 400.0);
        assert_eq!(l.tall["quest"], 500.0);
        assert!(l.apply_set("standard") && l.set_now() == Some("standard"));
        assert!(l.apply_set("all") && PARTS.iter().all(|p| l.is_on(p)) && l.set_now() == Some("all"));
        l.set_on("cheat", false);
        assert_eq!(l.set_now(), None, "an own choice");
        assert!(!l.apply_set("nope"));
        let mut card = Layout { preset: "card".into(), ..Layout::default() };
        assert!(card.apply_set("standard") && card.windows(), "the one card becomes single overlays");
        assert_eq!(l.json()["sets"], json!(["beginner", "standard", "all"]));
        // New users: the set „Einsteiger“ – with the boss (Loyd, 20.12.).
        let fresh = Layout { preset: "simple".into(), lean: true, ..Layout::default() };
        assert_eq!(fresh.set_now(), Some("beginner"));
        assert!(["quest", "boss", "build", "gems", "xp", ITEM].iter().all(|p| fresh.is_on(p)) && !fresh.is_on("map") && !fresh.is_on("info"));
        assert!(!super::super::lean::OFF_KEYS.contains(&super::super::builds::KEY), "„Dein Build“ works from the start");
        // The panel and the main window.
        // 2.3.0: a set asks first – „Aufräumen“ (tidy=1) or „Meine Plätze behalten“ (tidy=0); „Aufräumen“ and „Rückgängig“ beside.
        assert!(CONTROL.contains("data-set=\"${n}\"") && CONTROL.contains("/poe2/layout?do=set&v=${v}&tidy=${b.dataset.settidy}"));
        assert!(HUB.contains("function setsRow()") && HUB.contains("layout(`do=set&v=${encodeURIComponent(v)}&tidy=${d.lsettidy}`)"));
        for s in [CONTROL, HUB] {
            assert!(s.contains("do=tidy") && s.contains("do=untidy") && s.contains("do=tidyKeep"));
            assert_eq!(s.matches("keep: \"").count(), 3, "DE, EN, FR");
        }
        let sv = include_str!("server.rs");
        assert!(sv.contains("Some(\"tidy\") => {") && sv.contains("Some(\"untidy\") => {") && sv.contains("Some(\"tidyKeep\") => lay.tidy_ask = false,"));
        let mut l = Layout { preset: "pro".into(), ..Layout::default() };
        l.places.insert("quest".into(), (1, 2));
        l.room.insert("quest".into(), 200.0);
        tidy(&mut l, 1.15);
        assert!(l.places.is_empty() && l.room.is_empty() && !l.tidy_ask);
        assert_eq!(untidy(&mut l), Some(1.15));
        assert_eq!(l.places.get("quest"), Some(&(1, 2)), "Rückgängig: the places back");
        assert!(include_str!("server.rs").contains("Some(\"set\") => {"));
        assert_eq!(include_str!("../tips.js").matches("\"ctSet\": \"").count(), 3);
        for s in [CONTROL, HUB] {
            assert!(s.contains("beginner: \"Einsteiger\"") && s.contains("beginner: \"Beginner\"") && s.contains("beginner: \"Débutant\""));
        }
    }

    /// Die 6 Teilungen auf der Overlay-Seite – im eigenen Fenster der Teil, im alten nur noch, solange der neue aus ist.
    #[test]
    fn the_six_splits_on_the_page() {
        // 1. Build-Plan.
        assert!(PAGE.contains("function drawPlan(t)") && PAGE.contains("(planApart() ? \"\" : planPartHtml(b, t, false))"));
        // 2. The build's buttons in the bar.
        assert!(PAGE.contains("const btns = () => (barHasBuild() ? buildMainHtml(t) + buildMsgHtml(t) : buildBtnsHtml(t, b));") && PAGE.contains("function drawBarBuild(t)"));
        assert!(PAGE.contains(r#"<div class="barb obs-hide" id="barBuild" hidden data-p="bar"></div>"#));
        // 3. „Nicht verpassen“ out of the quest; the XP light in the quest only while the XP bar is off.
        assert!(PAGE.contains("[\"miss\", \"miss\", \"quest\"], [\"actMiss\", \"miss\", \"quest\"]"));
        // 4. The endgame plan out of the map tracker.
        assert!(PAGE.contains("[\"eplan\", \"egplan\", \"egplanSec\"]") && PAGE.contains("(showPlan && !apart(\"egplan\"))"));
        // 5. The Lexikon out of the bar; the bar's search button gone while it is on.
        assert!(PAGE.contains("[\"gloss\", \"lex\", \"bar\"]") && PAGE.contains("if (PART === \"bar\") $(\"search\").hidden = apart(\"lex\");"));
        // 6. The race out of the times.
        assert!(PAGE.contains("[\"loydLine\", \"race\", \"raceSec\"]") && PAGE.contains("if ((timesOn || PART === \"race\") && Object.keys(ly).length) {"));
        // The one card keeps everything together.
        assert!(PAGE.contains("const apart = (p) => !!PART;"));
        // Names DE/EN/FR in every window; the endgame overlay is now the map tracker.
        for f in [PAGE, HUB, include_str!("../panel.html"), CONTROL, include_str!("../stage.html")] {
            for n in ["plan: \"Build-Plan\"", "miss: \"Nicht verpassen\"", "egplan: \"Endgame-Plan\"", "lex: \"Lexikon\"", "race: \"Rennen gegen Loyd\"", "plan: \"Build plan\"", "race: \"Course contre Loyd\"", "endgame: \"Karten-Tracker\""] {
                assert!(f.contains(n), "{n}");
            }
        }
        // Edit mode: an example for each new one.
        assert_eq!(PAGE.matches("egplan: \"Im Endgame steht hier").count() + PAGE.matches("egplan: \"In the endgame your").count() + PAGE.matches("egplan: \"En fin de jeu, ton plan").count(), 3);
    }

    /// Panel und Hauptfenster in Gruppen: Kampagne, Build, Endgame, Werkzeuge – jedes neue Overlay mit eigener Seite.
    #[test]
    fn groups_and_pages_for_every_new_overlay() {
        assert!(CONTROL.contains("const GROUPS = [[\"campaign\", [\"quest\", \"miss\", \"map\", \"boss\", \"times\", \"race\", \"info\", \"xp\"]], [\"build\", [\"build\", \"gems\", \"plan\", \"gear\", \"item\"]], [\"endgame\", [\"endgame\", \"egplan\"]], [\"tools\", [\"bar\", \"lex\", \"keys\", \"notes\", \"cheat\", \"watch\"]]];"));
        let grouped: Vec<&str> = ["quest", "miss", "map", "boss", "times", "race", "info", "xp", "build", "gems", "plan", "gear", "item", "endgame", "egplan", "bar", "lex", "keys", "notes", "cheat", "watch"].to_vec();
        assert!(PARTS.iter().all(|p| grouped.contains(p)), "every overlay in a group");
        for p in ["miss", "race", "plan", "egplan", "lex"] {
            assert!(HUB.contains(&format!("[\"{p}\", \"")), "{p} in the sidebar");
            assert!(HUB.matches(&format!("{p}: [\"")).count() >= 3, "{p}: its page's words DE/EN/FR");
        }
        let w = &HUB[HUB.find("const WMIN = {").unwrap()..];
        let w = &w[..w.find('}').unwrap()];
        for p in PARTS.iter().filter(|p| wide_min(p) > WIDE_MIN) {
            assert!(w.contains(&format!("{p}: {}", wide_min(p) as i64)), "{p} in WMIN");
        }
    }
}

#[cfg(test)]
mod head_tests {
    use super::*;

    /// Umbau 4 (Loyd: „Kopfzeile nur „D…““): at its narrowest width every overlay's name fits beside the four buttons of the
    /// edit mode's head – in German, English and French (measured: about 6.9 px a letter, 150 px for the smaller buttons and the edges).
    #[test]
    fn every_head_fits_its_name() {
        let page = include_str!("page.html");
        for l in ["de", "en", "fr"] {
            let at = page.find(&format!("  {l}: {{ info: \"")).expect("the names");
            let line = &page[at..at + page[at..].find('\n').unwrap()];
            for p in PARTS {
                let from = line.find(&format!(" {p}: \"")).unwrap_or_else(|| panic!("{l}: {p}")) + p.len() + 4;
                let name = &line[from..from + line[from..].find('"').unwrap()];
                let need = 150.0 + 6.9 * name.chars().count() as f64;
                assert!(wide_min(p) >= need - 0.5, "{l}: „{name}“ needs {need:.0} px, {p} may be {} px", wide_min(p));
            }
        }
    }
}
