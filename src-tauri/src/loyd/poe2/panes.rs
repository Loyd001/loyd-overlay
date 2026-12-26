//! Spieltest j/k (Loyd, 20.12.: „Overlays, die unter einem offenen Spielfenster liegen, verschwinden kurz und kommen
//! sofort wieder, wenn es zu ist“): the game's own windows – left (Charakter, Fertigkeitenübersicht, Truhe, Optionen),
//! right (Inventar), the Esc menu in the middle, the full-screen ones (Passivbaum, Weltkarte, Atlas).
//!
//! Spieltest k (Loyd: „Was GGG duldet, nutzen wir.“): GGG's rules for apps next to the game allow reading the screen
//! once per manual key press. So: after a key that opens or closes a window of the game (its own keybinds, read once
//! from its settings file – only read, never written), and after Esc, the app looks **once** at a few points of the
//! screen (the windows' frames, measured on Loyd's screenshots as shares of the screen's height) and knows which windows
//! are open. Never more than one look per key press, never a look without one (no timer, no look at a click, none at
//! the space bar – it is pressed all the time in a fight), never the game's memory or network, nothing sent to the game.
//! Until the look (and when it cannot tell, e.g. a point under one of our own overlays) the key alone decides.
//!
//! - Space („Alle Fenster schließen“) closes all, without a look; Enter opens and closes the chat (letters typed there
//!   change nothing); Tab (the map overlay) and Alt (highlight) hide nothing.
//! - A click on a window's × closes it, a click on „Zurück zum Spiel“ the Esc menu; a new area closes all.
//! - An overlay whose window lies under an open one steps aside until it is closed; over the passive tree „Dein Build“
//!   stays (Loyd: „nächster Punkt“).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};

use parking_lot::Mutex;

use super::places::Edge;

/// A window of the game an overlay can lie under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// Charakter, Fertigkeitenübersicht, Truhe, Optionen: the left side, the whole height.
    Left,
    /// Inventar (also with Truhe and Händler).
    Right,
    /// The Esc menu in the middle.
    Menu,
    /// Weltkarte, Atlas: the whole screen.
    Full,
    /// The passive tree: the whole screen – „Dein Build“ stays.
    Passive,
    /// Spieltest m: the vendor's window („Handel“, opened with a click), middle left – with the inventory.
    Vendor,
}

/// Where each window lies (edge, x, y, w, h in screen heights, as `places::KEEP_OUT`). Measured on Loyd's screenshots
/// k-0b…k-9 (2560×1440): left windows 0…885 px, right 1675…2560 px (Loyd: „alle linken/rechten Overlays weg“, the whole
/// height), the Esc menu 1045…1515 × 270…770 px.
/// The vendor (k-2, l-9, m-4): 380…1295 × 245…1210 px.
pub const AREAS: [(Pane, Edge, f64, f64, f64, f64); 6] = [
    (Pane::Left, Edge::Left, 0.0, 0.0, 0.615, 1.0),
    (Pane::Right, Edge::Right, 0.0, 0.0, 0.615, 1.0),
    (Pane::Menu, Edge::Middle, -0.163, 0.1875, 0.327, 0.35),
    (Pane::Full, Edge::Width, 0.0, 0.0, 1.0, 1.0),
    (Pane::Passive, Edge::Width, 0.0, 0.0, 1.0, 1.0),
    (Pane::Vendor, Edge::Left, 0.264, 0.170, 0.635, 0.670),
];
/// Over the passive tree this one stays (Loyd, 20.12.).
pub const OVER_PASSIVE: &str = "build";

/// What one look can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Left,
    Right,
    Menu,
    /// The × at the top middle of the passive tree, the world map and the atlas.
    Full,
    /// The vendor's title plate („Handel“): bright gold, nowhere else there.
    Vendor,
}

/// The points looked at (edge, x, y in screen heights, the colour there when the window is open). Found on Loyd's
/// screenshots (2560×1440, UI brightness as he has it): the same in every one with that window open, smooth (they hold at
/// other resolutions), rare elsewhere – where the sets put no overlay (the frames' top, the Esc menu, the × of the
/// full-screen windows); a point under one of our windows over the game is left out. The left ones lie on the frame's
/// top every left window has (character, skills, options, chest, social: the same ornament, only the title differs).
/// Checked in `loyd_s_screenshots` against 25 of them; all 45 (h–l) also scaled to 1920×1080 and 1280×720 (scratchpad
/// script, reports 20. and 21.12.). Not the × itself: too small to hold when scaled.
pub const LOOKS: [(Look, Edge, f64, f64, [u8; 3]); 46] = [
    (Look::Left, Edge::Left, 0.2437, 0.0653, [255, 245, 173]),
    (Look::Left, Edge::Left, 0.3688, 0.0674, [232, 206, 133]),
    (Look::Left, Edge::Left, 0.4375, 0.0569, [97, 87, 72]),
    (Look::Left, Edge::Left, 0.1792, 0.0569, [90, 84, 73]),
    (Look::Left, Edge::Left, 0.1333, 0.0507, [72, 70, 67]),
    (Look::Left, Edge::Left, 0.0896, 0.0236, [53, 50, 45]),
    (Look::Left, Edge::Left, 0.3167, 0.0340, [118, 111, 87]),
    (Look::Left, Edge::Left, 0.4688, 0.0528, [77, 73, 63]),
    (Look::Left, Edge::Left, 0.1479, 0.0236, [64, 60, 55]),
    (Look::Left, Edge::Left, 0.2021, 0.0278, [53, 51, 45]),
    (Look::Right, Edge::Right, 0.3757, 0.0632, [255, 250, 182]),
    (Look::Right, Edge::Right, 0.2569, 0.0653, [237, 212, 140]),
    (Look::Right, Edge::Right, 0.4778, 0.0736, [104, 103, 93]),
    (Look::Right, Edge::Right, 0.1840, 0.0569, [107, 100, 77]),
    (Look::Right, Edge::Right, 0.5132, 0.0757, [94, 94, 85]),
    (Look::Right, Edge::Right, 0.1361, 0.0715, [109, 96, 64]),
    (Look::Right, Edge::Right, 0.4361, 0.0528, [94, 87, 79]),
    (Look::Right, Edge::Right, 0.4715, 0.0444, [80, 77, 70]),
    (Look::Right, Edge::Right, 0.4944, 0.0278, [67, 64, 58]),
    (Look::Right, Edge::Right, 0.1715, 0.0819, [65, 55, 35]),
    (Look::Menu, Edge::Middle, -0.0285, 0.3063, [54, 44, 26]),
    (Look::Menu, Edge::Middle, -0.1056, 0.4708, [39, 33, 20]),
    (Look::Menu, Edge::Middle, -0.0847, 0.3063, [54, 44, 26]),
    (Look::Menu, Edge::Middle, 0.0424, 0.4729, [49, 40, 24]),
    (Look::Menu, Edge::Middle, 0.1111, 0.4708, [39, 33, 20]),
    (Look::Menu, Edge::Middle, 0.0069, 0.3896, [53, 44, 25]),
    (Look::Menu, Edge::Middle, 0.0403, 0.4396, [32, 30, 25]),
    (Look::Menu, Edge::Middle, -0.0972, 0.4271, [54, 44, 26]),
    (Look::Menu, Edge::Middle, 0.0757, 0.4271, [54, 44, 26]),
    (Look::Menu, Edge::Middle, 0.0715, 0.2583, [45, 38, 23]),
    (Look::Full, Edge::Middle, 0.2444, 0.0285, [104, 23, 0]),
    (Look::Full, Edge::Middle, 0.2403, 0.0368, [66, 18, 2]),
    (Look::Full, Edge::Middle, 0.2299, 0.0306, [75, 7, 1]),
    (Look::Full, Edge::Middle, 0.0972, 0.0292, [185, 155, 101]),
    (Look::Vendor, Edge::Left, 0.6160, 0.1889, [240, 217, 152]),
    (Look::Vendor, Edge::Left, 0.6347, 0.1972, [235, 212, 147]),
    (Look::Vendor, Edge::Left, 0.6347, 0.1910, [237, 207, 136]),
    (Look::Vendor, Edge::Left, 0.5701, 0.1847, [224, 197, 130]),
    (Look::Vendor, Edge::Left, 0.5972, 0.1847, [224, 198, 130]),
    (Look::Vendor, Edge::Left, 0.6285, 0.1910, [223, 193, 126]),
    (Look::Vendor, Edge::Left, 0.5972, 0.2014, [227, 194, 124]),
    (Look::Vendor, Edge::Left, 0.5785, 0.1847, [219, 192, 127]),
    (Look::Vendor, Edge::Left, 0.6410, 0.1910, [214, 183, 123]),
    (Look::Vendor, Edge::Left, 0.6285, 0.1847, [212, 180, 107]),
    (Look::Vendor, Edge::Left, 0.6472, 0.1910, [202, 173, 102]),
    (Look::Vendor, Edge::Left, 0.6285, 0.1993, [195, 159, 94]),
];
/// How far a colour may be off (each of red, green, blue) and still count.
const TOLERANCE: i32 = 26;
/// How long after the key the look waits (the game draws its window first).
const LOOK_AFTER_MS: u64 = 220;
/// 2.3.1 (Loyd's game test of 26.12.: P, and every overlay stayed over the passive tree): the full-screen windows fade
/// in and out slowly – after 220 ms the look saw nothing of the tree yet and overruled the key. Opened, the key counts
/// and its look waits this long …
const FULL_OPEN_AFTER_MS: u64 = 2_500;
/// … closed, this long (it fades out quicker).
const FULL_CLOSE_AFTER_MS: u64 = 900;
/// So long after the key that opened a full-screen window a look that does not see it (still loading) changes nothing.
pub const FULL_TRUST_MS: i64 = 2_400;

/// A point of `LOOKS` on the game's picture `sw`×`sh` (px).
pub fn look_at(i: usize, sw: f64, sh: f64) -> (f64, f64) {
    let (_, edge, x, y, _) = LOOKS[i];
    let px = match edge {
        Edge::Left => x * sh,
        Edge::Right => sw - x * sh,
        Edge::Middle => sw / 2.0 + x * sh,
        Edge::Width => x * sw,
    };
    (px, y * sh)
}

/// What one look saw: per window open (true), shut (false) or not to tell (None: too many points under our overlays).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Seen {
    pub left: Option<bool>,
    pub right: Option<bool>,
    pub menu: Option<bool>,
    pub full: Option<bool>,
    pub vendor: Option<bool>,
}

/// From the colours at the points of `LOOKS` (None: not looked at – under one of our own windows): which windows are
/// open. Open when at least 4 of 5 points looked at match; at least 6 points needed (the × of the full-screen ones: 3 of
/// its 4). All black (the capture got nothing, e.g. exclusive full screen): nothing to tell.
pub fn judge(at: &[Option<[u8; 3]>]) -> Seen {
    let got: Vec<&[u8; 3]> = at.iter().flatten().collect();
    if got.is_empty() || got.iter().all(|c| c.iter().all(|v| *v < 8)) {
        return Seen::default();
    }
    let one = |look: Look, least: usize| {
        let mut used = 0;
        let mut hit = 0;
        for (i, z) in LOOKS.iter().enumerate().filter(|(_, z)| z.0 == look) {
            if let Some(Some(c)) = at.get(i) {
                used += 1;
                if fits(c, &z.4) {
                    hit += 1;
                }
            }
        }
        (used >= least).then(|| hit * 5 >= used * 4)
    };
    // Spieltest n: the menu's points lie inside the vendor's window (n-2 scaled matched 8 of 10) – with the vendor open the
    // menu is not told (Esc closes the vendor first).
    let vendor = one(Look::Vendor, 6);
    let menu = if vendor == Some(true) { None } else { one(Look::Menu, 6) };
    Seen { left: one(Look::Left, 6), right: one(Look::Right, 6), menu, full: one(Look::Full, 3), vendor }
}

/// A colour seen near enough the one of the point.
fn fits(c: &[u8; 3], want: &[u8; 3]) -> bool {
    (0..3).all(|k| (c[k] as i32 - want[k] as i32).abs() <= TOLERANCE)
}

/// One look in a few words, for the diagnosis file (counts only, nothing of the picture): per window the points that
/// matched of those looked at and what that made of it, how many lay under our windows, whether all was black.
pub fn told(at: &[Option<[u8; 3]>], s: Seen) -> String {
    let one = |look: Look, name: &str, r: Option<bool>| {
        let (mut used, mut hit) = (0, 0);
        for (i, z) in LOOKS.iter().enumerate().filter(|(_, z)| z.0 == look) {
            if let Some(Some(c)) = at.get(i) {
                used += 1;
                hit += usize::from(fits(c, &z.4));
            }
        }
        format!("{name} {hit}/{used} {}", match r { Some(true) => "open", Some(false) => "shut", None => "?" })
    };
    let under = at.iter().filter(|c| c.is_none()).count();
    let black = at.iter().flatten().all(|c| c.iter().all(|v| *v < 8));
    format!(
        "{}, {}, {}, {}, {}; {under} under our windows (not seen through){}",
        one(Look::Left, "left", s.left),
        one(Look::Right, "right", s.right),
        one(Look::Menu, "menu", s.menu),
        one(Look::Full, "full", s.full),
        one(Look::Vendor, "vendor", s.vendor),
        if black { ", all black" } else { "" }
    )
}

/// What a key of the game does here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    /// Opens or closes this window (and a look follows).
    Pane(Pane),
    /// Opens or closes another window of the game (where, only the look tells).
    Window,
    /// „Alle Fenster schließen“ – no look.
    CloseAll,
    /// The chat.
    Chat,
}

/// The game's keybinds that matter here (its settings file: name, what it does).
const NAMES: [(&str, Does); 22] = [
    ("open_character_panel", Does::Pane(Pane::Left)),
    ("open_skill_panel", Does::Pane(Pane::Left)),
    ("open_options", Does::Pane(Pane::Left)),
    ("open_inventory_panel", Does::Pane(Pane::Right)),
    ("open_cosmetics_inventory", Does::Pane(Pane::Right)),
    ("open_passive_skills_panel", Does::Pane(Pane::Passive)),
    ("open_world_panel", Does::Pane(Pane::Full)),
    ("open_atlas_screen", Does::Pane(Pane::Full)),
    ("open_atlas_passives_screen", Does::Pane(Pane::Full)),
    ("open_challenges_panel", Does::Window),
    ("open_social_panel", Does::Window),
    ("open_ladder_panel", Does::Window),
    ("open_mtx_stash", Does::Window),
    ("open_microtransaction_panel", Does::Window),
    ("open_market_panel", Does::Window),
    ("generic_league_key", Does::Window),
    ("generic_league_panel_key", Does::Window),
    ("open_expedition_panel", Does::Window),
    ("open_faction_influence_panel", Does::Window),
    ("open_poe2_events_panel", Does::Window),
    ("close_panels", Does::CloseAll),
    ("chat", Does::Chat),
];

/// A key: Windows key code and the modifier held (0 none, 1 Shift, 2 Ctrl, 3 Alt – as in the game's file).
pub type Key = (u32, u8);

/// The game's keys (from its settings file, else Loyd's: WASD, 20.12.).
#[derive(Debug, Clone, PartialEq)]
pub struct Keys {
    pub list: Vec<(Key, Does)>,
    /// Read from the game's file (else the standard).
    pub from_game: bool,
}

impl Default for Keys {
    /// Loyd's keybinds (k-9-tastenbelegung-1…9): C, G, O left; I, K right; P passive tree; U, Ctrl+U map and atlas;
    /// H, J, L, N, M, #, V, Ä, B other windows; Space closes all; Enter chat.
    fn default() -> Self {
        let p = |vk: u32, m: u8, d: Does| ((vk, m), d);
        Keys {
            list: vec![
                p(0x43, 0, Does::Pane(Pane::Left)),
                p(0x47, 0, Does::Pane(Pane::Left)),
                p(0x4F, 0, Does::Pane(Pane::Left)),
                p(0x49, 0, Does::Pane(Pane::Right)),
                p(0x4B, 0, Does::Pane(Pane::Right)),
                p(0x50, 0, Does::Pane(Pane::Passive)),
                p(0x55, 0, Does::Pane(Pane::Full)),
                p(0x55, 2, Does::Pane(Pane::Full)),
                p(0x48, 0, Does::Window),
                p(0x4A, 0, Does::Window),
                p(0x4C, 0, Does::Window),
                p(0x4E, 0, Does::Window),
                p(0x4D, 0, Does::Window),
                p(0xBF, 0, Does::Window),
                p(0x56, 0, Does::Window),
                p(0xDE, 0, Does::Window),
                p(0x42, 0, Does::Window),
                p(0x20, 0, Does::CloseAll),
                p(0x0D, 0, Does::Chat),
            ],
            from_game: false,
        }
    }
}

impl Keys {
    /// From the game's settings file (`poe2_production_Config.ini`): the section of the input mode in use
    /// (`[GENERAL] user_input_mode=wasd` → `[WASD_ACTION_KEYS]`, else `[ACTION_KEYS]`; the other one if that is empty).
    /// Values `73` or `85 2` (key code, modifier); `0`: not bound. Nothing usable: None.
    pub fn from_config(text: &str) -> Option<Keys> {
        let text = text.trim_start_matches('\u{feff}');
        let mut section = String::new();
        let mut wasd = false;
        let mut sections: std::collections::BTreeMap<String, Vec<(String, String)>> = Default::default();
        for line in text.lines() {
            let line = line.trim();
            if let Some(s) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                section = s.to_ascii_uppercase();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            if section == "GENERAL" && k == "user_input_mode" {
                wasd = v.eq_ignore_ascii_case("wasd");
            }
            sections.entry(section.clone()).or_default().push((k.to_string(), v.to_string()));
        }
        let read = |name: &str| -> Vec<(Key, Does)> {
            let Some(rows) = sections.get(name) else { return Vec::new() };
            let mut out = Vec::new();
            for (k, v) in rows {
                let Some(at) = NAMES.iter().position(|(n, _)| *n == k.as_str()) else { continue };
                let does = &NAMES[at].1;
                let mut parts = v.split_whitespace();
                let Some(vk) = parts.next().and_then(|x| x.parse::<u32>().ok()).filter(|vk| *vk > 0 && *vk < 256) else { continue };
                let m = parts.next().and_then(|x| x.parse::<u8>().ok()).filter(|m| *m <= 3).unwrap_or(0);
                out.push((at, ((vk, m), *does)));
            }
            // In the order of `NAMES`, not the file's (Loyd's has the cosmetics before the inventory).
            out.sort_by_key(|(at, _)| *at);
            out.into_iter().map(|(_, k)| k).collect::<Vec<(Key, Does)>>()
        };
        let (first, second) = if wasd { ("WASD_ACTION_KEYS", "ACTION_KEYS") } else { ("ACTION_KEYS", "WASD_ACTION_KEYS") };
        let mut list = read(first);
        if list.is_empty() {
            list = read(second);
        }
        if !list.iter().any(|(_, d)| matches!(d, Does::Pane(_))) {
            return None;
        }
        // Loyd's space bar both rolls and closes all: closing wins (it never looks).
        Some(Keys { list, from_game: true })
    }

    fn find(&self, key: Key) -> Option<Does> {
        // „Alle Fenster schließen“ first (the same key often rolls too).
        self.list.iter().filter(|(k, _)| *k == key).map(|(_, d)| *d).min_by_key(|d| !matches!(d, Does::CloseAll))
    }
}

/// The game's settings file (Dokumente\My Games\Path of Exile 2\poe2_production_Config.ini).
pub fn config_file() -> Option<std::path::PathBuf> {
    crate::loyd::documents_dir().map(|d| d.join("My Games").join("Path of Exile 2").join("poe2_production_Config.ini"))
}

/// Read once at the start, only read: the game's keys, else Loyd's.
pub fn load_keys() -> Keys {
    config_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| Keys::from_config(&String::from_utf8_lossy(&b))).unwrap_or_default()
}

const VK_ESCAPE: u32 = 0x1B;

/// What a key press did: whether what is open changed, whether a look follows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Press {
    pub changed: bool,
    pub look: bool,
    /// How long the look waits (ms; longer while a full-screen window fades in or out).
    pub wait: u64,
}

/// What the player has open, by his keys and the looks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub open: Vec<Pane>,
    /// The chat is open (typed letters are no keybinds).
    pub chat: bool,
    /// Keys held down now (a held key repeats – it counts once).
    held: Vec<u32>,
    /// The key that opened the left window (another left key switches it, the same closes it).
    left_by: Option<Key>,
    /// The last window key was the passive tree's (a full-screen window seen is the tree, not the map).
    passive_last: bool,
    /// Spieltest m: the last key opened the inventory (by the key; the look may catch it closing for a moment).
    right_by_key: bool,
    /// The last key was Esc – only then can the Esc menu have opened (a look after another key never opens it).
    esc_last: bool,
    /// 2.3.1: when a key opened the full-screen window that is open (ms; 0: none did).
    full_at: i64,
}

/// The passive tree, the map, the atlas.
fn full_screen(p: &Pane) -> bool {
    matches!(p, Pane::Full | Pane::Passive)
}

impl State {
    /// A key pressed (`mods`: 0 none, 1 Shift, 2 Ctrl, 3 Alt).
    pub fn key_down(&mut self, vk: u32, mods: u8, keys: &Keys) -> Press {
        self.key_down_at(vk, mods, keys, crate::clock::now_ms())
    }

    pub fn key_down_at(&mut self, vk: u32, mods: u8, keys: &Keys, now: i64) -> Press {
        if self.held.contains(&vk) {
            return Press::default();
        }
        self.held.push(vk);
        let before = self.open.clone();
        let mut look = false;
        self.right_by_key = false;
        self.esc_last = vk == VK_ESCAPE && !self.chat;
        if vk == VK_ESCAPE {
            if self.chat {
                self.chat = false;
            } else {
                // Esc closes what is open, or opens the menu – the look tells.
                if self.open.is_empty() {
                    self.open.push(Pane::Menu);
                } else {
                    self.open.clear();
                }
                self.left_by = None;
                look = true;
            }
        } else {
            match keys.find((vk, mods)) {
                Some(Does::Chat) => self.chat = !self.chat,
                _ if self.chat => {}
                Some(Does::CloseAll) => {
                    self.open.clear();
                    self.left_by = None;
                }
                Some(Does::Window) => {
                    self.passive_last = false;
                    look = true;
                }
                Some(Does::Pane(p)) => {
                    self.passive_last = p == Pane::Passive;
                    let had = self.open.contains(&p);
                    match p {
                        Pane::Left if had && self.left_by != Some((vk, mods)) => self.left_by = Some((vk, mods)),
                        Pane::Left | Pane::Right => {
                            self.open.retain(|o| !matches!(o, Pane::Full | Pane::Passive | Pane::Menu));
                            if had {
                                self.open.retain(|o| *o != p);
                            } else {
                                self.open.push(p);
                                self.right_by_key = p == Pane::Right;
                            }
                            if p == Pane::Left {
                                self.left_by = (!had).then_some((vk, mods));
                            }
                        }
                        _ => {
                            self.open.clear();
                            if !had {
                                self.open.push(p);
                            }
                        }
                    }
                    look = true;
                }
                None => {}
            }
        }
        let (was, is) = (before.iter().any(full_screen), self.open.iter().any(full_screen));
        if is && self.open != before {
            self.full_at = now;
        } else if !is {
            self.full_at = 0;
        }
        let wait = match (look, was, is) {
            (false, ..) => 0,
            (_, _, true) => FULL_OPEN_AFTER_MS,
            (_, true, _) => FULL_CLOSE_AFTER_MS,
            _ => LOOK_AFTER_MS,
        };
        Press { changed: self.open != before, look, wait }
    }

    pub fn key_up(&mut self, vk: u32) {
        self.held.retain(|k| *k != vk);
    }

    /// What a look saw: it decides; what it could not tell stays as the key made it.
    pub fn seen(&mut self, s: Seen) -> bool {
        self.seen_at(s, crate::clock::now_ms())
    }

    pub fn seen_at(&mut self, s: Seen, now: i64) -> bool {
        let before = self.open.clone();
        // Just opened by its key and not drawn yet: the key counts. (Was it really the other way round, the next key
        // pressed by hand looks again – `open_key_looks`.)
        let loading = self.full_at > 0 && now - self.full_at < FULL_TRUST_MS && self.open.iter().any(full_screen);
        match s.full {
            Some(false) if loading => return false,
            Some(true) => {
                let p = if self.passive_last { Pane::Passive } else { Pane::Full };
                self.open.retain(|o| !matches!(o, Pane::Full | Pane::Passive));
                self.open.push(p);
            }
            Some(false) => self.open.retain(|o| !matches!(o, Pane::Full | Pane::Passive)),
            None => {}
        }
        // Spieltest m (a chest open, I pressed: the look saw the inventory shut, the game had it open again a moment
        // later – a chest or the vendor never stands without the inventory): opened by the key, with one of those seen
        // open, the inventory stays open.
        let right = if s.right == Some(false) && self.right_by_key && (s.left == Some(true) || s.vendor == Some(true)) { None } else { s.right };
        // The Esc menu opens only with Esc (Spieltest m: Loyd's town matched 7 of its 9 points once).
        let menu = if s.menu == Some(true) && !self.esc_last && !self.open.contains(&Pane::Menu) { None } else { s.menu };
        for (p, on) in [(Pane::Left, s.left), (Pane::Right, right), (Pane::Menu, menu), (Pane::Vendor, s.vendor)] {
            match on {
                Some(true) if !self.open.contains(&p) => self.open.push(p),
                Some(false) => self.open.retain(|o| *o != p),
                _ => {}
            }
        }
        if !self.open.contains(&Pane::Left) {
            self.left_by = None;
        }
        self.open != before
    }

    /// A left click at x, y in the game's picture (px, its size `sw`×`sh`): on a window's ×, it closes; „Zurück zum
    /// Spiel“ closes the Esc menu, „Optionen“ there opens the options (left). Nothing is looked at.
    pub fn click(&mut self, x: f64, y: f64, sw: f64, sh: f64) -> bool {
        let before = self.open.clone();
        let near = |cx: f64, cy: f64| ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() <= CLOSE_R * sh;
        let mid = sw / 2.0;
        // The ×: left windows at 838, 90 px; the inventory at 2515, 90; the full-screen ones at 1622, 40 (2560×1440).
        if self.open.contains(&Pane::Left) && near(0.582 * sh, 0.0625 * sh) {
            self.open.retain(|o| *o != Pane::Left);
        }
        if self.open.contains(&Pane::Right) && near(sw - 0.031 * sh, 0.0625 * sh) {
            self.open.retain(|o| *o != Pane::Right);
        }
        // Spieltest m: the vendor's × at 1268, 270 px.
        if self.open.contains(&Pane::Vendor) && near(0.8806 * sh, 0.1875 * sh) {
            self.open.retain(|o| *o != Pane::Vendor);
        }
        if near(mid + 0.2375 * sh, 0.028 * sh) {
            self.open.retain(|o| !matches!(o, Pane::Full | Pane::Passive));
        }
        // The Esc menu's buttons: 1067…1493 px wide; „Zurück zum Spiel“ 338…382 px, „Optionen“ 405…450 px high.
        if self.open.contains(&Pane::Menu) && (x - mid).abs() <= 0.148 * sh {
            if (0.2347 * sh..=0.2653 * sh).contains(&y) {
                self.open.retain(|o| *o != Pane::Menu);
            } else if (0.281 * sh..=0.3125 * sh).contains(&y) && !self.open.contains(&Pane::Left) {
                self.open.push(Pane::Left);
            }
        }
        if !self.open.contains(&Pane::Left) {
            self.left_by = None;
        }
        self.open != before
    }

    /// A new area (the loading screen closes the game's windows), or the game gone.
    pub fn reset(&mut self) -> bool {
        let was = !self.open.is_empty() || self.chat;
        self.open.clear();
        self.chat = false;
        self.left_by = None;
        was
    }
}

/// How near the × a click counts (screen heights).
const CLOSE_R: f64 = 0.022;

fn area(p: Pane) -> &'static (Pane, Edge, f64, f64, f64, f64) {
    AREAS.iter().find(|x| x.0 == p).expect("every pane is listed")
}

/// Where a window of the game lies in its picture `sw`×`sh` (x, y, w, h).
pub fn rect(p: Pane, sw: f64, sh: f64) -> (f64, f64, f64, f64) {
    let z = area(p);
    super::places::zone(&("", z.1, z.2, z.3, z.4, z.5), sw, sh)
}

/// Whether the overlay `part` at `r` (x, y, w, h in the game's picture) lies under one of the windows `open`.
pub fn covered(part: &str, r: (f64, f64, f64, f64), open: &[Pane], sw: f64, sh: f64) -> bool {
    open.iter().any(|p| !(*p == Pane::Passive && part == OVER_PASSIVE) && super::places::hit(r, rect(*p, sw, sh)))
}

static STATE: Mutex<State> = Mutex::new(State { open: Vec::new(), chat: false, held: Vec::new(), left_by: None, passive_last: false, right_by_key: false, esc_last: false, full_at: 0 });
static KEYS: Mutex<Option<Keys>> = Mutex::new(None);
/// Counts every change (the windows' loop looks at once).
static SEQ: AtomicU64 = AtomicU64::new(0);
/// Counts the key presses that ask for a look; a look runs only for the newest (never more looks than presses).
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Looks done (diagnosis, tests).
static LOOKED: AtomicU64 = AtomicU64::new(0);

/// The game's windows open now.
pub fn open_now() -> Vec<Pane> {
    STATE.lock().open.clone()
}

pub fn seq() -> u64 {
    SEQ.load(Ordering::SeqCst)
}

pub fn looks_done() -> u64 {
    LOOKED.load(Ordering::SeqCst)
}

fn changed() {
    SEQ.fetch_add(1, Ordering::SeqCst);
    ANY.store(!STATE.lock().open.is_empty(), Ordering::SeqCst);
}

static ANY: AtomicBool = AtomicBool::new(false);

/// Whether one of the game's windows is open (asked by the mouse hook for every click – only an atomic read).
pub fn any_open() -> bool {
    ANY.load(Ordering::SeqCst)
}

/// A new area: all closed.
pub fn new_area() {
    if STATE.lock().reset() {
        changed();
    }
}

/// The setting „Bei offenen Spielfenstern ausblenden“ (on by default).
pub const KEY: &str = "loyd.poe2.paneHide";
static ON: AtomicBool = AtomicBool::new(false);

/// The setting now (the windows' loop reads it now and then); on: the watching starts.
pub fn set_on(on: bool) {
    if on {
        start();
    }
    if ON.swap(on, Ordering::SeqCst) != on {
        changed();
    }
}

pub fn on() -> bool {
    ON.load(Ordering::SeqCst)
}

/// Spieltest l (the left windows never seen: Loyd's main window stood maximized *behind* the game, and every point under
/// it was left out): our own windows that stand *over* the game now (physical px: x, y, w, h) – only those hide a point.
/// The windows above the game's in the order of windows, ours (this process), shown and not minimized.
#[cfg(windows)]
fn ours_over_game() -> Vec<(i32, i32, i32, i32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, GW_HWNDPREV};
    use windows::core::w;
    let Some(game) = unsafe { FindWindowW(None, w!("Path of Exile 2")) }.ok().filter(|h| !h.0.is_null()) else { return Vec::new() };
    let me = std::process::id();
    let mut out = Vec::new();
    let mut above = unsafe { GetWindow(game, GW_HWNDPREV) }.ok();
    for _ in 0..4096 {
        let Some(h) = above.filter(|h| !h.0.is_null()) else { break };
        above = unsafe { GetWindow(h, GW_HWNDPREV) }.ok();
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if pid != me || !unsafe { IsWindowVisible(h) }.as_bool() || unsafe { IsIconic(h) }.as_bool() {
            continue;
        }
        let mut r = RECT::default();
        if unsafe { GetWindowRect(h, &mut r) }.is_ok() {
            out.push((r.left, r.top, r.right - r.left, r.bottom - r.top));
        }
    }
    out
}

#[cfg(not(windows))]
fn ours_over_game() -> Vec<(i32, i32, i32, i32)> {
    Vec::new()
}

/// The game's picture on the screen (physical px: x, y, w, h), its window's inside; none: no game.
#[cfg(windows)]
pub fn game_rect() -> Option<(i32, i32, i32, i32)> {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect};
    use windows::core::w;
    let h = unsafe { FindWindowW(None, w!("Path of Exile 2")) }.ok().filter(|h| !h.0.is_null())?;
    let mut r = RECT::default();
    unsafe { GetClientRect(h, &mut r) }.ok()?;
    let mut p = POINT { x: 0, y: 0 };
    let _ = unsafe { ClientToScreen(h, &mut p) };
    let (w, hh) = (r.right - r.left, r.bottom - r.top);
    (w > 100 && hh > 100).then_some((p.x, p.y, w, hh))
}

#[cfg(not(windows))]
pub fn game_rect() -> Option<(i32, i32, i32, i32)> {
    None
}

/// The one look: one copy of the game's picture from the screen, the colours at the points of `LOOKS` (mean of 3×3),
/// none under our own windows. Nothing kept.
#[cfg(windows)]
fn look_once(g: (i32, i32, i32, i32), ours: &[(i32, i32, i32, i32)]) -> Option<Vec<Option<[u8; 3]>>> {
    use windows::Win32::Graphics::Gdi::*;
    let (gx, gy, gw, gh) = g;
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = gw;
    info.bmiHeader.biHeight = -gh;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB.0;
    let mut px = vec![0u8; gw as usize * gh as usize * 4];
    let ok = unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bm = CreateCompatibleBitmap(screen, gw, gh);
        let old = SelectObject(mem, bm.into());
        let copied = BitBlt(mem, 0, 0, gw, gh, Some(screen), gx, gy, SRCCOPY).is_ok();
        SelectObject(mem, old);
        let rows = if copied { GetDIBits(mem, bm, 0, gh as u32, Some(px.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) } else { 0 };
        let _ = DeleteObject(bm.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        rows == gh
    };
    if !ok {
        return None;
    }
    let (sw, sh) = (gw as f64, gh as f64);
    Some(
        (0..LOOKS.len())
            .map(|i| {
                let (x, y) = look_at(i, sw, sh);
                let (ax, ay) = (gx + x.round() as i32, gy + y.round() as i32);
                let under = ours.iter().any(|r| ax >= r.0 - 3 && ay >= r.1 - 3 && ax < r.0 + r.2 + 3 && ay < r.1 + r.3 + 3);
                let mut s = [0u32; 3];
                let mut n = 0u32;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (qx, qy) = (x.round() as i32 + dx, y.round() as i32 + dy);
                        if qx < 0 || qy < 0 || qx >= gw || qy >= gh {
                            continue;
                        }
                        let o = (qy as usize * gw as usize + qx as usize) * 4;
                        // BGRx
                        s[0] += px[o + 2] as u32;
                        s[1] += px[o + 1] as u32;
                        s[2] += px[o] as u32;
                        n += 1;
                    }
                }
                let c = (n > 0).then(|| [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8])?;
                // Spieltest n (the vendor's plate under the see-through part of one of our windows – 11 of its 12
                // points left out): under one of our windows a point counts when it has the colour of the game's window
                // open – ours shows nothing there; else it is left out (ours drawn there).
                (!under || fits(&c, &LOOKS[i].4)).then_some(c)
            })
            .collect(),
    )
}

#[cfg(not(windows))]
fn look_once(_g: (i32, i32, i32, i32), _ours: &[(i32, i32, i32, i32)]) -> Option<Vec<Option<[u8; 3]>>> {
    None
}

/// After a key press: one look, a little later (the game draws its window first) – unless another key press came in
/// between (then only its look runs). Never more looks than key presses.
fn look_soon(wait: u64) -> u64 {
    let me = ASKED.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if ASKED.load(Ordering::SeqCst) != me || !on() || !crate::loyd::games::poe2_in_front() {
            return;
        }
        let Some(g) = game_rect() else { return };
        let ours = ours_over_game();
        let n = LOOKED.fetch_add(1, Ordering::SeqCst) + 1;
        let Some(at) = look_once(g, &ours) else {
            crate::loyd::diag::line("panes: a look got no picture");
            return;
        };
        let s = judge(&at);
        // What it saw, for the next game test (the first looks of a start only; never anything of the picture).
        if n <= 40 {
            crate::loyd::diag::line(&format!("panes: look {n}: {}", told(&at, s)));
        }
        let (moved, open) = {
            let mut st = STATE.lock();
            (st.seen(s), st.open.clone())
        };
        hint_after_look(&open);
        if moved {
            changed();
        }
    });
    me
}

/// Spieltest m (Loyd: „An Truhe und Händler drückt praktisch jeder Strg“ – Strg+Klick moves and sells): in town and in
/// the hideout a press on Ctrl alone is a key press too – one look (Ctrl going down, not its repeat; none in the chat).
/// Never in a fight (other areas), never at a click.
pub fn ctrl_looks(vk: u32, fresh: bool, calm: bool, chat: bool) -> bool {
    matches!(vk, 0x11 | 0xA2 | 0xA3) && fresh && calm && !chat
}

/// loyd-overlay: Spieltest q (Loyd: „Truhe auf, Strg, weglaufen – die Overlays bleiben weg“): the game closes a chest or
/// the vendor when you walk away – by a click, which is never looked at. So while a game window is known open (the
/// overlays under it hidden), any key pressed by hand asks for one look: a skill, a flask, WASD, Ctrl. Only its first
/// going down (no repeat), not in the chat, not with Ctrl/Alt held (Ctrl+C reads the clipboard), at most one every
/// `OPEN_LOOK_GAP_MS`. Nothing open known: as before (window keys, Esc, Ctrl in town).
pub const OPEN_LOOK_GAP_MS: i64 = 200;
static OPEN_LOOK_AT: AtomicI64 = AtomicI64::new(0);

pub fn open_key_looks(fresh: bool, open: bool, chat: bool, mods: u8, since_last: i64) -> bool {
    fresh && open && !chat && !matches!(mods, 2 | 3) && since_last >= OPEN_LOOK_GAP_MS
}

/// Shift, Ctrl, Alt (either side) and the Windows keys.
fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0xA0..=0xA5 | 0x5B | 0x5C)
}

/// The look a Ctrl press asked for (0: none).
static CTRL_LOOK: AtomicU64 = AtomicU64::new(0);

/// Another key came with the Ctrl (Ctrl+C …): its look does not run.
fn cancel_ctrl_look() {
    let me = CTRL_LOOK.swap(0, Ordering::SeqCst);
    // A newer number than the look's: it does not run (`look_soon` runs only the newest).
    if me != 0 {
        let _ = ASKED.compare_exchange(me, me + 1, Ordering::SeqCst, Ordering::SeqCst);
    }
}

/// In town or in the hideout now (the last area of the log) – only there Ctrl asks for a look.
static CALM: AtomicBool = AtomicBool::new(false);

pub fn set_calm(calm: bool) {
    CALM.store(calm, Ordering::SeqCst);
    // A new area: the hint may come once again (in the next town), the one showing goes.
    HINT_HERE.store(false, Ordering::SeqCst);
    if HINT_NOW.swap(false, Ordering::SeqCst) {
        changed();
    }
}

/// loyd-overlay: Spieltest o (Loyd: „Hinweis erschien auf der Charakterauswahl“) – really in the game world: the log
/// showed an area since the last login, character selection or game start (`parser::Event::CharSelect`), and the
/// game runs. At the login and the character selection the last town of the log does not count: no hint, no Ctrl look.
static WORLD: AtomicBool = AtomicBool::new(false);

pub fn set_world(on: bool) {
    if WORLD.swap(on, Ordering::SeqCst) != on && !on && HINT_NOW.swap(false, Ordering::SeqCst) {
        changed();
    }
}

/// In town or hideout and in the game world: only there Ctrl asks for a look and a click may bring the hint.
fn calm() -> bool {
    CALM.load(Ordering::SeqCst) && WORLD.load(Ordering::SeqCst)
}

/// Spieltest n (Loyd: „Sofort-Hinweis“): a click in town or hideout with no game window known open – a chest or the
/// vendor may have opened (a click is never looked at) – brings at once, at the top middle: „Truhe oder Händler offen?
/// Drück kurz Strg oder I …“. It stays until Ctrl or the inventory key is pressed, 15 s pass (Spieltest o) or „× Nicht mehr anzeigen“ is
/// clicked; at most once per town visit. Off for good once the player did it (the key, and the look then saw a chest or
/// the vendor) or with ×; Settings turn it on again.
pub const HINT_KEY: &str = "loyd.poe2.paneHint";
static HINT_ON: AtomicBool = AtomicBool::new(true);
/// Shown in this town visit already.
static HINT_HERE: AtomicBool = AtomicBool::new(false);
/// Showing now.
static HINT_NOW: AtomicBool = AtomicBool::new(false);
/// Ctrl or the inventory key pressed while it showed: the next look tells whether it worked.
static HINT_TRIED: AtomicBool = AtomicBool::new(false);
/// Done (or „Nicht mehr anzeigen“): to be kept off (`take_hint_off`).
static HINT_OFF: AtomicBool = AtomicBool::new(false);

pub fn set_hint_on(on: bool) {
    HINT_ON.store(on, Ordering::SeqCst);
}

/// loyd-overlay: Spieltest o (Loyd: „nach 15 Sekunden von selbst weg“) – how long the hint shows. Gone by itself it
/// is not learned: the next town visit brings it again, until it worked once or „Nicht mehr anzeigen“.
pub const HINT_SHOWN_MS: i64 = 15_000;
/// When it came (ms).
static HINT_AT: AtomicI64 = AtomicI64::new(0);

/// The hint shows now.
pub fn hint_now() -> bool {
    hint_now_at(crate::clock::now_ms())
}

/// The hint shows at `now` – after `HINT_SHOWN_MS` it goes by itself.
pub fn hint_now_at(now: i64) -> bool {
    if !HINT_NOW.load(Ordering::SeqCst) {
        return false;
    }
    if now - HINT_AT.load(Ordering::SeqCst) >= HINT_SHOWN_MS {
        if HINT_NOW.swap(false, Ordering::SeqCst) {
            changed();
        }
        return false;
    }
    true
}

/// How long the hint still shows (ms).
pub fn hint_left(now: i64) -> i64 {
    (HINT_AT.load(Ordering::SeqCst) + HINT_SHOWN_MS - now).clamp(0, HINT_SHOWN_MS)
}

/// „× Nicht mehr anzeigen“.
pub fn hint_never() {
    HINT_NOW.store(false, Ordering::SeqCst);
    HINT_OFF.store(true, Ordering::SeqCst);
    changed();
}

/// Whether the hint is to be switched off for good now (once).
pub fn take_hint_off() -> bool {
    HINT_OFF.swap(false, Ordering::SeqCst)
}

/// A click would bring the hint now (never in the edit mode or the Vorführ-Modus).
fn hint_armed() -> bool {
    HINT_ON.load(Ordering::SeqCst) && calm() && !HINT_HERE.load(Ordering::SeqCst) && on() && !super::demo::on() && !EDITING.load(Ordering::SeqCst)
}

/// The overlays' edit mode is on (the controls open).
static EDITING: AtomicBool = AtomicBool::new(false);

pub fn set_editing(on: bool) {
    EDITING.store(on, Ordering::SeqCst);
}

/// The mouse hook asks this for every click (atomics only): a game window known open, or the hint armed.
fn click_wanted() -> bool {
    any_open() || hint_armed()
}

/// A left click (never looked at): with nothing known open and the hint armed, it shows.
pub fn hint_click(nothing_open: bool, armed: bool) -> bool {
    if !(nothing_open && armed) {
        return false;
    }
    HINT_HERE.store(true, Ordering::SeqCst);
    HINT_AT.store(crate::clock::now_ms(), Ordering::SeqCst);
    HINT_NOW.store(true, Ordering::SeqCst);
    true
}

/// A key: Ctrl or the inventory key while the hint shows – it goes, the look decides whether it worked.
pub fn hint_key(ctrl_or_inventory: bool) -> bool {
    if ctrl_or_inventory && HINT_NOW.swap(false, Ordering::SeqCst) {
        HINT_TRIED.store(true, Ordering::SeqCst);
        return true;
    }
    false
}

/// After a look: tried, and a chest (a left window) or the vendor is open now – learned, off for good.
pub fn hint_after_look(open: &[Pane]) {
    // Spieltest r: the waypoint's window (full screen, „Teleportieren“) counts too.
    if HINT_TRIED.swap(false, Ordering::SeqCst) && open.iter().any(|p| matches!(p, Pane::Left | Pane::Vendor | Pane::Full)) {
        HINT_OFF.store(true, Ordering::SeqCst);
    }
}

/// Starts watching the keys (once) and the clicks; only while PoE2 is in front does anything count.
pub fn start() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let keys = load_keys();
        crate::loyd::diag::line(&format!(
            "panes: keys {} ({} window keys); one look at a few points of the screen after a window key or Esc (in town and hideout also after Ctrl alone), none at a click, the space bar or Ctrl+C; a click in town with nothing open may bring the hint (noticed, not looked at)",
            if keys.from_game { "from the game's settings file (read only)" } else { "standard (Loyd's)" },
            keys.list.iter().filter(|(_, d)| matches!(d, Does::Pane(_) | Does::Window)).count()
        ));
        *KEYS.lock() = Some(keys);
        let (tx, rx) = std::sync::mpsc::channel::<(u32, bool)>();
        *SENDER.lock() = Some(tx);
        std::thread::Builder::new()
            .name("loyd-panes".into())
            .spawn(move || {
                for (vk, down) in rx {
                    if !down {
                        STATE.lock().key_up(vk);
                        continue;
                    }
                    if !crate::loyd::games::poe2_in_front() {
                        continue;
                    }
                    let fresh = !STATE.lock().held.contains(&vk);
                    // Ctrl and another key (Ctrl+C: the item check reads the clipboard): no look for the Ctrl.
                    if !is_modifier(vk) {
                        cancel_ctrl_look();
                    }
                    let keys = KEYS.lock().clone().unwrap_or_default();
                    if fresh && hint_key(matches!(vk, 0x11 | 0xA2 | 0xA3) || keys.find((vk, mods_held())) == Some(Does::Pane(Pane::Right))) {
                        changed();
                    }
                    let p = STATE.lock().key_down(vk, mods_held(), &keys);
                    if p.changed {
                        changed();
                    }
                    if p.look && on() {
                        look_soon(p.wait);
                    } else if ctrl_looks(vk, fresh, calm(), STATE.lock().chat) && on() {
                        let me = look_soon(LOOK_AFTER_MS);
                        CTRL_LOOK.store(me, Ordering::SeqCst);
                    } else if on() && {
                        let now = crate::clock::now_ms();
                        let ctrl = matches!(vk, 0x11 | 0xA2 | 0xA3);
                        open_key_looks(fresh, any_open(), STATE.lock().chat, if ctrl { 0 } else { mods_held() }, now - OPEN_LOOK_AT.load(Ordering::SeqCst))
                    } {
                        OPEN_LOOK_AT.store(crate::clock::now_ms(), Ordering::SeqCst);
                        let me = look_soon(LOOK_AFTER_MS);
                        // Ctrl alone: a key after it (Ctrl+C) takes its look back, as in town.
                        if matches!(vk, 0x11 | 0xA2 | 0xA3) {
                            CTRL_LOOK.store(me, Ordering::SeqCst);
                        }
                    }
                }
            })
            .ok();
        hook();
        crate::loyd::mouse::on_click(click_wanted, Box::new(|x, y| {
            if !crate::loyd::games::poe2_in_front() {
                return;
            }
            if let Some((gx, gy, gw, gh)) = game_rect() {
                if STATE.lock().click((x - gx) as f64, (y - gy) as f64, gw as f64, gh as f64) {
                    changed();
                }
            }
            // Spieltest n: noticed only – never a look at a click.
            if hint_click(STATE.lock().open.is_empty(), hint_armed()) {
                changed();
            }
        }));
    });
}

static SENDER: Mutex<Option<std::sync::mpsc::Sender<(u32, bool)>>> = Mutex::new(None);

/// The modifier held, as the game's file writes it: 2 Ctrl, 3 Alt, 1 Shift, 0 none.
#[cfg(windows)]
fn mods_held() -> u8 {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
    let down = |k: u16| unsafe { GetAsyncKeyState(k as i32) } as u16 & 0x8000 != 0;
    if down(VK_CONTROL.0) {
        2
    } else if down(VK_MENU.0) {
        3
    } else if down(VK_SHIFT.0) {
        1
    } else {
        0
    }
}

#[cfg(not(windows))]
fn mods_held() -> u8 {
    0
}

/// The keyboard hook on a thread of its own: it only passes each key on (to `start`'s thread) and lets it through.
#[cfg(windows)]
fn hook() {
    std::thread::Builder::new()
        .name("loyd-keys-watch".into())
        .spawn(|| {
            use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
            use windows::Win32::UI::WindowsAndMessaging::*;
            unsafe extern "system" fn proc_(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
                if code >= 0 {
                    let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
                    let msg = wparam.0 as u32;
                    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                    let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
                    // Only the player's own presses – not keys an app sends (our item check sends Ctrl+C).
                    let made = info.flags.0 & LLKHF_INJECTED.0 != 0;
                    if (down || up) && !made {
                        if let Some(tx) = SENDER.lock().as_ref() {
                            let _ = tx.send((info.vkCode, down));
                        }
                    }
                }
                unsafe { CallNextHookEx(None, code, wparam, lparam) }
            }
            unsafe {
                if SetWindowsHookExW(WH_KEYBOARD_LL, Some(proc_), None, 0).is_err() {
                    tracing::warn!("loyd: key watch not set");
                    return;
                }
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
            }
        })
        .ok();
}

#[cfg(not(windows))]
fn hook() {}

#[cfg(test)]
mod tests {
    use super::*;

    const C: u32 = 0x43;
    const G: u32 = 0x47;
    const I: u32 = 0x49;
    const P: u32 = 0x50;
    const U: u32 = 0x55;
    const SPACE: u32 = 0x20;
    const ENTER: u32 = 0x0D;

    fn press(s: &mut State, vk: u32) -> Press {
        press_m(s, vk, 0)
    }

    fn press_m(s: &mut State, vk: u32, m: u8) -> Press {
        let p = s.key_down(vk, m, &Keys::default());
        s.key_up(vk);
        p
    }

    /// Loyd's keys (k-9): C/G left, I right, P tree, U map; another left key switches the left window, the same closes
    /// it; a held key counts once; each window key asks for one look.
    #[test]
    fn keys_open_and_close() {
        let mut s = State::default();
        let p = press(&mut s, C);
        assert!(p.changed && p.look && s.open == vec![Pane::Left]);
        assert!(press(&mut s, I).changed && s.open == vec![Pane::Left, Pane::Right]);
        let p = press(&mut s, G);
        assert!(!p.changed && p.look && s.open == vec![Pane::Left, Pane::Right], "G after C: still a left window");
        assert!(press(&mut s, G).changed && s.open == vec![Pane::Right], "G again closes it");
        assert!(s.key_down(I, 0, &Keys::default()).changed && s.open.is_empty());
        assert_eq!(s.key_down(I, 0, &Keys::default()), Press::default(), "held: it repeats, nothing, no look");
        s.key_up(I);
        press(&mut s, C);
        assert!(press(&mut s, P).changed && s.open == vec![Pane::Passive], "the tree takes the whole screen");
        assert!(press(&mut s, U).changed && s.open == vec![Pane::Full]);
        assert!(press_m(&mut s, U, 2).look, "Ctrl+U: the atlas");
        assert!(!press(&mut s, 0x41).look, "A (walking): nothing, no look");
    }

    /// 2.3.1, Loyd's game test of 26.12. (05:33:09, „full 0/4 shut“ right after P, all overlays over the tree): what the
    /// look saw then changes nothing, only „Dein Build“ stays; once drawn the look sees it, and P closes it again.
    #[test]
    fn the_passive_tree_fades_in_slowly() {
        let none = Seen { left: Some(false), right: Some(false), menu: Some(false), full: Some(false), vendor: None };
        let keys = Keys::default();
        let mut s = State::default();
        let p = s.key_down_at(P, 0, &keys, 10_000);
        assert!(p.changed && p.look && p.wait == FULL_OPEN_AFTER_MS && FULL_OPEN_AFTER_MS as i64 > FULL_TRUST_MS, "the look waits longer for a full-screen window");
        s.key_up(P);
        assert!(!s.seen_at(none, 10_220) && s.open == vec![Pane::Passive], "not drawn yet: the key counts");
        // Any other key in that time (it looks too): the same.
        s.key_down_at(0x41, 0, &keys, 11_000);
        s.key_up(0x41);
        assert!(!s.seen_at(none, 11_220) && s.open == vec![Pane::Passive]);
        for part in ["quest", "gems", "map", "times", "plan", "bar", "lex", "info", "keys", "xp"] {
            assert!(covered(part, (320.0, 130.0, 256.0, 380.0), &s.open, 2560.0, 1440.0), "{part} goes");
        }
        assert!(!covered("build", (320.0, 130.0, 256.0, 380.0), &s.open, 2560.0, 1440.0), "„Dein Build“ stays");
        assert!(!s.seen_at(Seen { full: Some(true), ..none }, 12_000) && s.open == vec![Pane::Passive]);
        // Later a look that does not see it any more decides (closed with a click, walked away).
        let mut t = s.clone();
        assert!(t.seen_at(none, 10_000 + FULL_TRUST_MS) && t.open.is_empty());
        // P again: closed at once; its look waits too (the tree fades out).
        let p = s.key_down_at(P, 0, &keys, 20_000);
        assert!(p.changed && p.wait == FULL_CLOSE_AFTER_MS && s.open.is_empty());
        assert!(!s.seen_at(none, 20_900) && s.open.is_empty());
        // The side windows are as quick as before.
        let mut s = State::default();
        assert!(s.key_down_at(I, 0, &keys, 1_000).wait == LOOK_AFTER_MS);
        // P typed somewhere it opens nothing: its own look, after the trust, puts the overlays back.
        let mut s = State::default();
        s.key_down_at(P, 0, &keys, 1_000);
        assert!(s.seen_at(none, 1_000 + FULL_OPEN_AFTER_MS as i64) && s.open.is_empty());
    }

    /// Loyd (20.12.): the space bar closes all – without a look (it rolls all the time in a fight); Enter (chat), Tab
    /// (map overlay) and Alt hide nothing and never look; letters in the chat count nothing; Esc there closes the chat.
    #[test]
    fn space_chat_and_the_rest() {
        let mut s = State::default();
        press(&mut s, C);
        press(&mut s, I);
        let p = press(&mut s, SPACE);
        assert!(p.changed && !p.look && s.open.is_empty());
        assert_eq!(press(&mut s, SPACE), Press::default(), "in a fight: nothing, never a look");
        for vk in [0x09, 0x12] {
            assert_eq!(press(&mut s, vk), Press::default(), "Tab, Alt");
        }
        press(&mut s, I);
        assert!(!press(&mut s, ENTER).look && s.chat);
        assert_eq!(press(&mut s, C), Press::default(), "typed in the chat");
        assert!(!press(&mut s, VK_ESCAPE).look && !s.chat && s.open == vec![Pane::Right], "Esc closes the chat only");
        assert!(!press_m(&mut s, C, 2).look, "Ctrl+C (item check) is no window key");
    }

    /// Esc: with something open it closes, with nothing the menu – a look follows either way and decides.
    #[test]
    fn escape_and_the_look() {
        let mut s = State::default();
        let p = press(&mut s, VK_ESCAPE);
        assert!(p.look && s.open == vec![Pane::Menu]);
        // The look: the menu and the options (k-8).
        assert!(s.seen(Seen { left: Some(true), right: Some(false), menu: Some(true), full: Some(false), ..Default::default() }));
        assert_eq!(s.open, vec![Pane::Menu, Pane::Left]);
        // A look that cannot tell the menu (points under an overlay): the key's guess stays.
        press(&mut s, VK_ESCAPE);
        assert!(!s.seen(Seen { left: Some(false), right: Some(false), menu: None, full: Some(false), ..Default::default() }));
        assert!(s.open.is_empty());
        // B (Runenbuch): only the look knows where it is.
        let p = press(&mut s, 0x42);
        assert!(p.look && !p.changed);
        assert!(s.seen(Seen { left: Some(true), ..Default::default() }) && s.open == vec![Pane::Left]);
        // P, then the look sees a full-screen window: the tree (Dein Build stays), U: the map.
        press(&mut s, P);
        s.seen(Seen { full: Some(true), left: Some(false), right: Some(false), menu: Some(false), ..Default::default() });
        assert_eq!(s.open, vec![Pane::Passive]);
        press(&mut s, U);
        s.seen(Seen { full: Some(true), ..Default::default() });
        assert_eq!(s.open, vec![Pane::Full]);
        // The look says shut although the key opened: the look wins (e.g. the key was typed somewhere else).
        press(&mut s, SPACE);
        press(&mut s, I);
        assert!(s.seen(Seen { right: Some(false), ..Default::default() }) && s.open.is_empty());
    }

    /// Loyd's screenshots (2560×1440): the colours at the points of `LOOKS` (testdata/panes-samples.txt, only numbers)
    /// – every window seen right, nothing seen where nothing is open (town, fight, NPC, Händler with inventory, map …).
    #[test]
    fn loyd_s_screenshots() {
        let text = include_str!("testdata/panes-samples.txt");
        let mut n = 0;
        for line in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let mut f = line.split('|');
            let (name, truth, cols) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap());
            let at: Vec<Option<[u8; 3]>> = cols
                .split_whitespace()
                .map(|h| Some([0, 2, 4].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())))
                .collect();
            assert_eq!(at.len(), LOOKS.len(), "{name}");
            let s = judge(&at);
            let has = |w: &str| Some(truth.split_whitespace().any(|t| t == w));
            let menu = if has("vendor") == Some(true) { None } else { has("menu") };
            assert_eq!((s.left, s.right, s.menu, s.full, s.vendor), (has("left"), has("right"), menu, has("full"), has("vendor")), "{name}");
            // Our overlays over some points (e.g. one moved there): with 3 of 10 left, still right or „not to tell“.
            let mut part = at.clone();
            for i in (0..part.len()).step_by(3) {
                part[i] = None;
            }
            let s = judge(&part);
            for (got, w) in [(s.left, "left"), (s.right, "right"), (s.menu, "menu"), (s.full, "full"), (s.vendor, "vendor")] {
                assert!(got.is_none() || got == has(w), "{name} {w} with points covered");
            }
            n += 1;
        }
        assert!(n >= 31);
        assert_eq!(judge(&vec![Some([0, 0, 0]); LOOKS.len()]), Seen::default(), "black (nothing captured): nothing to tell");
        assert_eq!(judge(&vec![None; LOOKS.len()]), Seen::default(), "all under our overlays");
        assert!(told(&vec![Some([0, 0, 0]); LOOKS.len()], Seen::default()).ends_with("0 under our windows (not seen through), all black"));
    }

    /// Spieltest l (J and the chest never seen: Loyd's main window stood maximized behind the game, every point under
    /// it was left out): only our windows *over* the game hide a point – found in the order of windows, not all of ours.
    #[test]
    fn only_our_windows_over_the_game_hide_a_point() {
        let src = include_str!("panes.rs");
        let f = &src[src.find("fn ours_over_game()").unwrap()..];
        let f = &f[..f.find("\n}\n").unwrap()];
        assert!(f.contains("GetWindow(game, GW_HWNDPREV)") && f.contains("std::process::id()") && f.contains("IsIconic"));
        assert!(src.contains("let ours = ours_over_game();"));
        assert!(!src.contains(&["webview", "_windows()"].concat()), "never every window of ours");
    }

    /// Every point of `LOOKS` lies on the screen, in a game place (Esc menu, top middle) or above the knob's line (the
    /// frames' top) – where the sets put no overlay; one moved there by hand covers the point and it is left out
    /// (`look_once`). On 16:9, 16:10 and 21:9.
    #[test]
    fn the_points_lie_where_no_overlay_is() {
        for (sw, sh) in [(2560.0, 1440.0), (1920.0, 1080.0), (1920.0, 1200.0), (3440.0, 1440.0)] {
            let zones = super::super::places::keep_out(sw, sh);
            for i in 0..LOOKS.len() {
                let (x, y) = look_at(i, sw, sh);
                assert!(x > 0.0 && y > 0.0 && x < sw && y < sh, "{i} on the screen");
                // The vendor's title plate lies in the column the sets fill: checked below (`the_vendor_s_plate_is_free`).
                if LOOKS[i].0 == Look::Vendor {
                    continue;
                }
                let in_zone = zones.iter().any(|z| x >= z.0 && x <= z.0 + z.2 && y >= z.1 && y <= z.1 + z.3);
                let top = y < super::super::places::knob(sw, sh, 1.0).1;
                assert!(in_zone || top, "{i} ({x}, {y}) {sw}×{sh}: in a game place or above the knob");
            }
        }
    }

    /// Spieltest m: Ctrl alone asks for one look in town and hideout (its press, not its repeat; not in the chat, not in a
    /// fight); another key with it (Ctrl+C) takes the look back. A chest with I: the look catching the inventory shut for a
    /// moment does not close it. The Esc menu only after Esc. The vendor: seen, closed by its ×, by Esc, by space.
    #[test]
    fn ctrl_the_chest_and_the_vendor() {
        assert!(ctrl_looks(0xA2, true, true, false) && ctrl_looks(0x11, true, true, false) && ctrl_looks(0xA3, true, true, false));
        assert!(!ctrl_looks(0xA2, false, true, false), "held: its repeat");
        assert!(!ctrl_looks(0xA2, true, false, false), "not in town: never (a fight)");
        assert!(!ctrl_looks(0xA2, true, true, true), "the chat");
        assert!(!ctrl_looks(0x43, true, true, false) && !ctrl_looks(0xA0, true, true, false), "C, Shift");
        assert!(is_modifier(0xA2) && is_modifier(0xA0) && is_modifier(0xA4) && !is_modifier(0x43));
        // Ctrl, then C before its look: the look does not run.
        let me = ASKED.fetch_add(1, Ordering::SeqCst) + 1;
        CTRL_LOOK.store(me, Ordering::SeqCst);
        cancel_ctrl_look();
        assert_ne!(ASKED.load(Ordering::SeqCst), me, "taken back");
        assert_eq!(CTRL_LOOK.load(Ordering::SeqCst), 0);
        // m-2/m-3: chest and inventory open by a click; I: the look sees the chest, the inventory shut for a moment.
        let mut s = State::default();
        press(&mut s, I);
        s.seen(Seen { left: Some(true), right: Some(false), menu: Some(false), full: Some(false), vendor: Some(false) });
        assert_eq!(s.open, vec![Pane::Right, Pane::Left], "one I is enough");
        // C open, I closes the inventory: shut means shut.
        let mut s = State::default();
        press(&mut s, C);
        press(&mut s, I);
        press(&mut s, I);
        s.seen(Seen { left: Some(true), right: Some(false), ..Default::default() });
        assert_eq!(s.open, vec![Pane::Left]);
        // The Esc menu seen after Ctrl (Loyd's town matched 7 of 9 points): not taken; after Esc it is.
        let mut s = State::default();
        press(&mut s, 0xA2);
        s.seen(Seen { menu: Some(true), ..Default::default() });
        assert!(s.open.is_empty());
        // m-4: the vendor with the inventory, seen at a Ctrl; its × closes it, Esc closes all.
        press(&mut s, 0xA2);
        assert!(s.seen(Seen { left: Some(false), right: Some(true), menu: Some(false), full: Some(false), vendor: Some(true) }));
        assert_eq!(s.open, vec![Pane::Right, Pane::Vendor]);
        assert!(s.click(1268.0, 270.0, 2560.0, 1440.0) && s.open == vec![Pane::Right], "the vendor's ×");
        press(&mut s, VK_ESCAPE);
        assert!(s.open.is_empty());
        // What lies under the vendor: Dein Build (285…545) yes, the quest at the left edge (15…255) no.
        let v = [Pane::Vendor];
        assert!(covered("build", (285.0, 123.0, 260.0, 555.0), &v, 2560.0, 1440.0));
        assert!(!covered("quest", (15.0, 374.0, 240.0, 242.0), &v, 2560.0, 1440.0));
        assert!(covered("gems", (555.0, 123.0, 260.0, 430.0), &v, 2560.0, 1440.0));
        // Only the player's presses: keys an app sends are not watched.
        let src = include_str!("panes.rs");
        assert!(src.contains(&["let made = info.flags.0 & ", "LLKHF_INJECTED.0 != 0;"].concat()));
    }

    /// Spieltest n: the hint – a click in town with nothing open brings it (once per visit, never while editing),
    /// Ctrl or the inventory key takes it away, and when the look then sees a chest or the vendor it is off for good;
    /// a new area may bring it once more; „Nicht mehr anzeigen“ switches it off too.
    #[test]
    fn the_hint_after_a_click_in_town() {
        set_on(true);
        set_hint_on(true);
        set_editing(false);
        set_world(true);
        set_calm(false);
        assert!(!hint_armed(), "not in a fight");
        set_calm(true);
        assert!(hint_armed());
        set_editing(true);
        assert!(!hint_armed(), "the controls open");
        set_editing(false);
        assert!(!hint_click(false, hint_armed()), "a game window known open: no hint");
        assert!(hint_click(true, hint_armed()) && hint_now());
        assert!(!hint_armed(), "once per town visit");
        assert!(!hint_key(false) && hint_now(), "another key: it stays");
        assert!(hint_key(true) && !hint_now(), "Ctrl or I: it goes");
        hint_after_look(&[Pane::Right]);
        assert!(!take_hint_off(), "only the inventory: not learned yet");
        set_calm(true);
        assert!(hint_click(true, hint_armed()) && hint_key(true));
        hint_after_look(&[Pane::Right, Pane::Vendor]);
        assert!(take_hint_off() && !take_hint_off(), "learned: off for good (once)");
        set_calm(true);
        assert!(hint_click(true, hint_armed()) && hint_key(true));
        hint_after_look(&[Pane::Full]);
        assert!(take_hint_off(), "Spieltest r: the waypoint (Ctrl) counts as learned too");
        set_calm(true);
        assert!(hint_click(true, hint_armed()));
        hint_never();
        assert!(!hint_now() && take_hint_off(), "„Nicht mehr anzeigen“");
        // Spieltest o: after 15 s it goes by itself – not learned, the next town visit brings it again.
        set_calm(true);
        assert!(hint_click(true, hint_armed()));
        let at = crate::clock::now_ms();
        assert!(hint_now_at(at + HINT_SHOWN_MS - 1_000) && hint_left(at) > HINT_SHOWN_MS - 2_000);
        assert!(!hint_now_at(at + HINT_SHOWN_MS + 1) && !hint_now(), "gone after 15 s");
        assert!(!take_hint_off(), "gone by itself: not off for good");
        assert!(!hint_armed(), "not again in this visit");
        set_calm(true);
        assert!(hint_armed(), "the next town visit: again");
        // Spieltest o (Loyd: „Hinweis auf der Charakterauswahl“): at the login or the character selection the last
        // town of the log does not count – no hint, no Ctrl look; one showing goes.
        assert!(hint_click(true, hint_armed()) && hint_now());
        set_world(false);
        assert!(!hint_now(), "logged out: the hint goes");
        set_calm(true);
        assert!(!hint_armed() && !calm(), "at the character selection: no hint, no Ctrl look");
        assert!(!ctrl_looks(0x11, true, calm(), false));
        set_world(true);
        assert!(hint_armed() && calm(), "in town again");
        set_calm(false);
        // Spieltest q: while a game window is open any key by hand asks for one look (walking away closes a chest by a
        // click, which is never looked at); not its repeat, not in the chat, not with Ctrl/Alt, at most one per 0.2 s;
        // nothing open: no look for other keys.
        assert!(open_key_looks(true, true, false, 0, 10_000), "Q, 1, W with the chest open");
        assert!(!open_key_looks(false, true, false, 0, 10_000), "held: its repeat");
        assert!(!open_key_looks(true, false, false, 0, 10_000), "nothing open: as before");
        assert!(!open_key_looks(true, true, true, 0, 10_000), "typing in the chat");
        assert!(!open_key_looks(true, true, false, 2, 10_000) && !open_key_looks(true, true, false, 3, 10_000), "Ctrl+C, Alt+…");
        assert!(!open_key_looks(true, true, false, 0, OPEN_LOOK_GAP_MS - 1) && open_key_looks(true, true, false, 1, OPEN_LOOK_GAP_MS), "at most one per 0.2 s");
        let me_src = include_str!("panes.rs");
        let thread = &me_src[me_src.find("let p = STATE.lock().key_down(vk, mods_held(), &keys);").unwrap()..me_src.find("hook();\n        crate::loyd::mouse::on_click").unwrap()];
        assert!(thread.contains("open_key_looks(fresh, any_open(), STATE.lock().chat,") && thread.matches("look_soon(").count() == 3, "one look per press");
        // Only noticed: the click never looks.
        let src = include_str!("panes.rs");
        let f = &src[src.find("on_click(click_wanted").unwrap()..];
        let f = &f[..f.find("}));").unwrap()];
        assert!(!f.contains("look_soon") && f.contains("hint_click("));
    }

    /// Spieltest n (Loyd: „Prüfpunkte so wählen, dass sie mit den Standard-Plätzen aller Sets nie verdeckt sind“): of
    /// the vendor's 12 points at most 1 lies under a box of any set on 16:9 and 16:10 screens – far more than the 6 needed.
    /// Not 21:9: there the beginners' set fills that place (and where the vendor stands there is not measured yet).
    #[test]
    fn the_vendor_s_plate_is_free() {
        use super::super::{parts, places};
        for set in parts::SETS {
            let mut l = parts::Layout { preset: "pro".into(), ..Default::default() };
            l.apply_set(set);
            let on: Vec<&'static str> = parts::PARTS.iter().copied().filter(|p| l.is_on(p)).collect();
            for (sw, sh, dpi) in [(1920.0, 1080.0, 1.0), (1536.0, 864.0, 1.25), (1280.0, 720.0, 1.5), (2560.0, 1440.0, 1.0), (2048.0, 1152.0, 1.25), (3840.0, 2160.0, 1.0), (1920.0, 1200.0, 1.0)] {
                let f = places::plan(&l, &on, sw, sh, places::first_scale(sh), dpi, &[]);
                let under = (0..LOOKS.len())
                    .filter(|i| LOOKS[*i].0 == Look::Vendor)
                    .filter(|i| {
                        let (x, y) = look_at(*i, sw, sh);
                        f.places.iter().any(|(p, (bx, by, bh))| {
                            let bw = if *p == parts::KNOB { *bh } else { l.width(p) * f.scale };
                            x >= *bx && x <= bx + bw && y >= *by && y <= by + bh
                        })
                    })
                    .count();
                assert!(under <= 1, "{set} {sw}×{sh}: {under} of the vendor's points under a box");
            }
        }
    }

    /// The game's settings file: WASD mode → its section; `85 2` is Ctrl+U; 0 is unbound; a BOM; nothing usable: None.
    #[test]
    fn keys_from_the_game_s_file() {
        let ini = "\u{feff}[GENERAL]\nuser_input_mode=wasd\n[WASD_ACTION_KEYS]\nopen_inventory_panel=73\nopen_atlas_passives_screen=85 2\nopen_atlas_screen=0\nclose_panels=32\nuse_dodge_roll=32\nchat=13\nopen_character_panel=88\n[ACTION_KEYS]\nopen_inventory_panel=74\n";
        let k = Keys::from_config(ini).expect("read");
        assert!(k.from_game);
        assert_eq!(k.find((73, 0)), Some(Does::Pane(Pane::Right)), "WASD section, not ACTION_KEYS");
        assert_eq!(k.find((74, 0)), None);
        assert_eq!(k.find((85, 2)), Some(Does::Pane(Pane::Full)));
        assert_eq!(k.find((32, 0)), Some(Does::CloseAll), "space: closes (and rolls)");
        assert_eq!(k.find((88, 0)), Some(Does::Pane(Pane::Left)), "a key changed by the player");
        let click = "[GENERAL]\nuser_input_mode=click\n[ACTION_KEYS]\nopen_inventory_panel=74\n";
        assert_eq!(Keys::from_config(click).unwrap().find((74, 0)), Some(Does::Pane(Pane::Right)));
        assert!(Keys::from_config("[ACTION_KEYS]\nchat=13\n").is_none());
        assert!(Keys::from_config("kaputt").is_none());
        // Spieltest l: in the order of `NAMES` (Loyd's file has the cosmetics before the inventory).
        let both = "[GENERAL]\nuser_input_mode=wasd\n[WASD_ACTION_KEYS]\nopen_cosmetics_inventory=75\nopen_inventory_panel=73\n";
        assert_eq!(Keys::from_config(both).unwrap().list.first().map(|k| k.0), Some((73, 0)));
        // With a changed key the state follows it.
        let mut s = State::default();
        assert!(s.key_down(88, 0, &k).changed && s.open == vec![Pane::Left]);
    }

    /// A click on the ×, on „Zurück zum Spiel“ or „Optionen“ in the Esc menu (k-8); elsewhere nothing. A new area
    /// closes all.
    #[test]
    fn clicks_and_a_new_area() {
        let (sw, sh) = (2560.0, 1440.0);
        let mut s = State::default();
        press(&mut s, C);
        press(&mut s, I);
        assert!(!s.click(1200.0, 700.0, sw, sh));
        assert!(s.click(838.0, 90.0, sw, sh) && s.open == vec![Pane::Right], "k-4: the left ×");
        assert!(s.click(2515.0, 90.0, sw, sh) && s.open.is_empty(), "the inventory's ×");
        press(&mut s, P);
        assert!(s.click(1622.0, 40.0, sw, sh) && s.open.is_empty(), "k-5: the tree's ×");
        press(&mut s, VK_ESCAPE);
        assert!(s.click(1280.0, 427.0, sw, sh) && s.open == vec![Pane::Menu, Pane::Left], "„Optionen“");
        assert!(s.click(1280.0, 360.0, sw, sh) && s.open == vec![Pane::Left], "„Zurück zum Spiel“");
        assert!(s.reset() && s.open.is_empty());
    }

    /// What lies under which (Loyd's k-0b…k-5, 2560×1440): left windows take every left overlay, the inventory every
    /// right one, the menu what is under it, the tree all but „Dein Build“.
    #[test]
    fn what_lies_under_which() {
        let (sw, sh) = (2560.0, 1440.0);
        let left_ones = [("info", (20.0, 195.0, 235.0, 120.0)), ("quest", (20.0, 385.0, 235.0, 140.0)), ("boss", (20.0, 640.0, 235.0, 250.0)), ("build", (290.0, 130.0, 235.0, 540.0)), ("plan", (290.0, 695.0, 235.0, 240.0)), ("gems", (561.0, 130.0, 235.0, 420.0)), ("times", (561.0, 850.0, 235.0, 240.0))];
        let right_ones = [("cheat", (1760.0, 735.0, 235.0, 55.0)), ("lex", (2020.0, 735.0, 235.0, 60.0)), ("gear", (2290.0, 870.0, 235.0, 95.0)), ("xp", (2020.0, 925.0, 235.0, 40.0)), ("watch", (1705.0, 1085.0, 235.0, 45.0))];
        let bottom = [("bar", (1060.0, 1230.0, 233.0, 120.0)), ("keys", (1330.0, 1230.0, 233.0, 80.0))];
        for (p, r) in left_ones {
            assert!(covered(p, r, &[Pane::Left], sw, sh) && !covered(p, r, &[Pane::Right], sw, sh), "{p}");
        }
        for (p, r) in right_ones {
            assert!(covered(p, r, &[Pane::Right], sw, sh) && !covered(p, r, &[Pane::Left], sw, sh), "{p}");
        }
        for (p, r) in bottom {
            assert!(!covered(p, r, &[Pane::Left, Pane::Right, Pane::Menu], sw, sh), "{p}");
            assert!(covered(p, r, &[Pane::Full], sw, sh));
        }
        assert!(!covered("build", (290.0, 130.0, 235.0, 540.0), &[Pane::Passive], sw, sh), "Dein Build over the tree");
        assert!(covered("gems", (561.0, 130.0, 235.0, 420.0), &[Pane::Passive], sw, sh));
        assert!(!covered("times", (561.0, 850.0, 235.0, 240.0), &[Pane::Menu], sw, sh), "the menu: only what is under it");
        // Full HD the same, by its height.
        assert!(covered("info", (15.0, 150.0, 176.0, 90.0), &[Pane::Left], 1920.0, 1080.0) && !covered("info", (15.0, 150.0, 176.0, 90.0), &[Pane::Right], 1920.0, 1080.0));
    }
}
