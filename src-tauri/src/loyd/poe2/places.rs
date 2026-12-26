//! Umbau (2.3.0, Loyd, 20.12.: „Jedes Overlay hat seinen eigenen festen Platz. Wer es einschaltet, sieht es sofort am
//! richtigen Platz – ohne Überlappung, ohne Verschieben. Verschieben nur, wenn man es selbst will.“): where the overlays
//! stand. A pure calculation on the game's screen in logical px (the same in the app, the main window's preview and the
//! test), as parts of the screen – it fits 1920×1080 to 3840×2160 at 100 to 150 % alike.
//!
//! - **Keep-out zones** (`KEEP_OUT`, measured on Loyd's screenshots at 2560×1440, Spieltest i): the game's own places –
//!   buffs top left, the area's name top middle, the character's surroundings in the middle (not the whole height),
//!   the minimap and the quest list right, both orbs with their values above them, flasks, skills, the XP bar. In
//!   screen heights from the edge they hang on (the HUD keeps its size by the height), so 16:10 and 21:9 fit too.
//! - **Room** (`regions`): the left side under the buffs, the right side under the quest list, top right between the
//!   area's name and the minimap, a strip below the middle between flasks and skills (small ones). Never under the knob.
//! - **Each overlay its core** (`core_height`, Spieltest i: „Ein Kasten, der nur seine Überschrift zeigt, darf es nie
//!   geben“): never less room than its core content; above it all get the same share of what they want, and what a
//!   column has left goes to the ones cut in it (`arrange`).
//! - **Too little room** (Loyd's order): more room (above), fairer shares, then the whole UI smaller – never below 75 %
//!   of the size usual on that screen –, only then the least needed overlays left out (`plan`, `DROP`), with a word in
//!   the panel.
//! - **One place per overlay, never two seen at once over each other**: an overlay of the campaign and one of the endgame
//!   („Nur wenn passend“ – exactly one of them shows) may share a place; nothing else does (`Seen`, `together`).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::BTreeMap;

use super::parts::{self, Layout, KNOB, PARTS};

/// When an overlay can be seen (by its „Nur wenn passend“ rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Whenever it is on.
    Always,
    /// Only in the campaign (never in a map, never after the first map).
    Campaign,
    /// Only in the endgame or in a map.
    Endgame,
}

/// When `part` can be seen with this layout's rules (`parts::fits`): the campaign ones and the endgame ones never at once.
pub fn seen(lay: &Layout, part: &str) -> Seen {
    if !lay.fits_only(part) {
        return Seen::Always;
    }
    match part {
        "quest" | "map" | "race" | "times" | "miss" => Seen::Campaign,
        "endgame" | "egplan" => Seen::Endgame,
        _ => Seen::Always,
    }
}

/// Whether two overlays can show at the same time (then they must never lie over each other).
pub fn together(a: Seen, b: Seen) -> bool {
    !matches!((a, b), (Seen::Campaign, Seen::Endgame) | (Seen::Endgame, Seen::Campaign))
}

/// Where a game place hangs: on the left edge, the right edge (x from the right edge to its right side), the middle
/// (x from the middle) – x and w in screen heights –, or across the whole width (x and w as parts of the width).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Middle,
    Width,
}

/// The game's own places (name, edge, x, y, w, h; y and h in screen heights). Spieltest i (Loyd, 2560×1440, 20.12.): the
/// buffs end at 112 px, the area's name and its line below at 166 px, the minimap reaches 2207…2560 × 0…320 px, the quest
/// list 1883…2560 × 324…670 px (0.50 with room for one more quest), „Leben/Schild“ starts at 1066 px left of 324 px,
/// „Mana/Wille“ the same on the right, the flasks and the menu 0…770 × 1224…1440 px, the skills 1854…2560 × 1224…1440 px,
/// the XP bar from 1397 px. The character's surroundings: the middle third from below the name to 0.84 of the height
/// (Loyd: „nicht die ganze Höhe“) – below it a strip for small ones.
pub const KEEP_OUT: [(&str, Edge, f64, f64, f64, f64); 10] = [
    ("Buff-Leiste", Edge::Left, 0.0, 0.0, 0.40, 0.078),
    ("Gebietsname", Edge::Middle, -0.30, 0.0, 0.60, 0.115),
    ("Spielfigur", Edge::Middle, -0.30, 0.115, 0.60, 0.725),
    ("Minikarte", Edge::Right, 0.0, 0.0, 0.245, 0.225),
    ("Quest-Liste", Edge::Right, 0.0, 0.225, 0.47, 0.275),
    ("Leben und Schild", Edge::Left, 0.0, 0.74, 0.225, 0.26),
    ("Fläschchen und Menü", Edge::Left, 0.0, 0.85, 0.535, 0.15),
    ("Erfahrungsbalken", Edge::Width, 0.0, 0.97, 1.0, 0.03),
    ("Fertigkeiten", Edge::Right, 0.0, 0.85, 0.49, 0.15),
    ("Mana und Wille", Edge::Right, 0.0, 0.74, 0.225, 0.26),
];

/// One game place on a screen `sw`×`sh` (x, y, w, h).
pub fn zone(z: &(&str, Edge, f64, f64, f64, f64), sw: f64, sh: f64) -> (f64, f64, f64, f64) {
    let (_, edge, x, y, w, h) = *z;
    let (x0, w) = match edge {
        Edge::Left => (x * sh, w * sh),
        Edge::Right => (sw - (x + w) * sh, w * sh),
        Edge::Middle => (sw / 2.0 + x * sh, w * sh),
        Edge::Width => (x * sw, w * sw),
    };
    (x0.max(0.0), y * sh, w.min(sw), h * sh)
}

/// The keep-out zones on a screen `sw`×`sh` (x, y, w, h).
pub fn keep_out(sw: f64, sh: f64) -> Vec<(f64, f64, f64, f64)> {
    KEEP_OUT.iter().map(|z| zone(z, sw, sh)).collect()
}

/// The gap between two overlays and the margin at the screen's edge.
pub fn gap(sw: f64) -> f64 {
    (sw * 0.004).max(8.0)
}

fn margin(sw: f64) -> f64 {
    (sw * 0.006).max(8.0)
}

/// The loyd.gg knob: top left, below the buffs (x, y, size). Spieltest i (Loyd: „Rennen gegen Loyd lag unter dem
/// runden loyd.gg-Knopf“): nothing of ours goes there.
pub fn knob(sw: f64, sh: f64, s: f64) -> (f64, f64, f64) {
    (margin(sw), 0.078 * sh + gap(sw), parts::knob_size() * s.clamp(0.5, 2.0))
}

/// Where overlays may stand (name, x0, y0, x1, y1, columns from the right): L the left side under the buffs, R the
/// right side under the quest list, T top right between the area's name and the minimap, B the strip below the
/// character between flasks and skills (small ones).
pub fn regions(sw: f64, sh: f64) -> [(char, f64, f64, f64, f64, bool); 4] {
    let (g, m) = (gap(sw), margin(sw));
    let mid = |x: f64| sw / 2.0 + x * sh;
    [
        ('L', m, m, mid(-0.30) - g, sh - m, false),
        ('R', mid(0.30) + g, 0.50 * sh + g, sw - m, sh - m, true),
        ('T', mid(0.30) + g, m, sw - 0.245 * sh - g, 0.225 * sh - g, true),
        ('B', 0.535 * sh + g, 0.84 * sh + g, sw - 0.49 * sh - g, 0.97 * sh - g, false),
    ]
}

/// One overlay to place: its width and the height it wants (logical px, the UI size in), the least it may get (its
/// core content – more scrolls inside), whether it keeps its height (a pulled height), and when it is seen.
#[derive(Debug, Clone)]
pub struct Want {
    pub part: &'static str,
    pub w: f64,
    pub h: f64,
    pub min: f64,
    pub keep: bool,
    pub seen: Seen,
}

/// The overlays' order: core first (left column from the top), then as the panel lists them.
const ORDER: [&str; 20] = ["info", "quest", "miss", "boss", "build", "gems", "plan", "map", "times", "race", "notes", "gear", "lex", "cheat", "bar", "keys", "xp", "watch", "endgame", "egplan"];

/// Spieltest i (Loyd: „lieber weglassen als unter ~75 % schrumpfen“): the least needed first – only when nothing else
/// helps. Quest, „Dein Build“, Gemmen, Boss and Mini-Infos are never left out.
pub const DROP: [&str; 15] = ["cheat", "watch", "lex", "keys", "notes", "race", "gear", "egplan", "plan", "times", "bar", "map", "miss", "endgame", "xp"];

/// Spieltest i: the UI is never made smaller than this share of the size usual on that screen (`first_scale` at its
/// real height, Windows' scaling taken out).
pub const EFFECTIVE_MIN: f64 = 0.75;

/// Small ones: the strip below the character first, then beside the game's controls.
fn region_order(part: &str) -> [char; 4] {
    match part {
        "xp" | "race" | "keys" | "watch" | "bar" => ['B', 'R', 'L', 'T'],
        _ => ['L', 'R', 'T', 'B'],
    }
}

/// In the edit mode a box without a heading of its own gets the edit head over its content (the page pushes it down,
/// `body.neo.editing .card`); a box with a heading gets the edit head over that heading instead (`ehOver`).
pub const EDIT_HEAD: f64 = 38.0;

/// Spieltest i (Loyd: „Kerninhalt je Overlay festlegen = Mindesthöhe, nie kleiner“): each overlay's core content
/// (logical px at UI size 1, the window's margin in, measured in the Vorführ-Modus) – what it shows at the least:
/// Mini-Infos whole with its button; Quest the head, two steps and „Danach“; Nicht verpassen two entries; Boss the name,
/// the damage and three tips; Dein Build the build, the next Ascendancy point and the next passive point (the sketch
/// gets smaller); Gemmen the next gem, „Als Nächstes schneiden“ and the copy buttons; Build-Plan the progress and three
/// next steps; Gebiets-Guide the goal, the way and what is worth it; Zeiten the clock and the act; Ausrüstung the hint or
/// the first pieces; Karten-Tracker the map now and today; Endgame-Plan three steps; Hinweise one hint whole; the small
/// ones whole. Those without a heading of their own get room for the edit head too (`EDIT_HEAD`).
pub fn core_height(part: &str) -> f64 {
    let core = match part {
        "info" => 156.0,
        "quest" => 170.0,
        "miss" => 150.0,
        "boss" => 278.0,
        "build" => 372.0,
        "gems" => 272.0,
        "plan" => 264.0,
        "map" => 190.0,
        "times" => 120.0,
        "race" => 76.0,
        "notes" => 100.0,
        "gear" => 130.0,
        "lex" => 80.0,
        "cheat" => 150.0,
        // 2.3.1: with a build's buttons and the foot whole (measured: 164 px).
        "bar" => 168.0,
        // loyd-overlay: Spieltest s – a fourth line (Ctrl in town): 98 px measured, as much room to spare as before.
        "keys" => 112.0,
        "xp" => 60.0,
        "watch" => 62.0,
        "endgame" => 130.0,
        "egplan" => 200.0,
        _ => 90.0,
    };
    if headed(part) {
        // The edit head over the heading reaches 8 px further than the heading (page.html `ehover`).
        core + 8.0
    } else {
        core + EDIT_HEAD
    }
}

/// The overlays whose box starts with a heading of its own: in the edit mode the edit head lies over it (no room needed).
pub fn headed(part: &str) -> bool {
    matches!(part, "quest" | "boss" | "build" | "gems" | "plan" | "map" | "times" | "gear" | "endgame")
}

/// What each overlay that is `on` wants with this layout and the UI size `s`: its width, its usual height (a pulled
/// height wins), never less than its core.
pub fn wants(lay: &Layout, on: &[&'static str], s: f64) -> Vec<Want> {
    let s = s.clamp(0.5, 2.0);
    on.iter()
        .filter(|p| PARTS.contains(p))
        .map(|p| {
            let min = core_height(p) * s;
            let h = lay.tall.get(*p).map_or(parts::usual_height(p) * s, |t| t * s).max(min);
            Want { part: p, w: lay.width(p) * s, h, min, keep: lay.tall.contains_key(*p), seen: seen(lay, p) }
        })
        .collect()
}

/// Overlays that share one place: an endgame one with a campaign one (exactly one of them shows) – the endgame with the
/// quest, the endgame plan with the area guide, else with the tallest campaign one left. Each place in `ORDER`.
fn units(items: &[Want]) -> Vec<Vec<usize>> {
    let pos = |p: &str| ORDER.iter().position(|o| *o == p).unwrap_or(99);
    let mut idx: Vec<usize> = (0..items.len()).collect();
    idx.sort_by_key(|&i| pos(items[i].part));
    let mut taken = vec![false; items.len()];
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut pair_of: BTreeMap<usize, usize> = BTreeMap::new();
    let ends: Vec<usize> = idx.iter().copied().filter(|&i| items[i].seen == Seen::Endgame).collect();
    for e in ends {
        let wish = match items[e].part {
            "endgame" => "quest",
            "egplan" => "map",
            _ => "",
        };
        let free = |i: &usize| items[*i].seen == Seen::Campaign && !pair_of.contains_key(i) && !pair_of.values().any(|v| v == i);
        let c = idx.iter().copied().filter(free).find(|&i| items[i].part == wish).or_else(|| {
            idx.iter().copied().filter(free).max_by(|&a, &b| items[a].h.total_cmp(&items[b].h))
        });
        if let Some(c) = c {
            pair_of.insert(c, e);
        }
    }
    for i in idx {
        if taken[i] || pair_of.values().any(|v| *v == i) {
            continue;
        }
        taken[i] = true;
        let mut u = vec![i];
        if let Some(&e) = pair_of.get(&i) {
            taken[e] = true;
            u.push(e);
        }
        out.push(u);
    }
    out
}

/// A column of overlays: x, width, its top and bottom, the units in it (top to bottom).
#[derive(Debug, Clone)]
struct Col {
    x: f64,
    w: f64,
    top: f64,
    bottom: f64,
    units: Vec<usize>,
}

/// Every overlay `items` on the screen `sw`×`sh` (logical px) with the UI size `s`, never two seen at once over each
/// other, none in a keep-out zone, none under the knob, all on the screen: each place (x, y, height). The knob top left.
/// Every one gets at least its core; above it all the same share of what they want (Spieltest i: „gerechter
/// verteilen“), and what a column has left goes to the ones cut in it – no gap below a box that is cut. None: it does
/// not fit even with every one at its core.
pub fn arrange(items: &[Want], sw: f64, sh: f64, s: f64) -> Option<BTreeMap<&'static str, (f64, f64, f64)>> {
    let units = units(items);
    let desired = |u: &Vec<usize>| u.iter().map(|&i| items[i].h).fold(0.0, f64::max);
    let least = |u: &Vec<usize>| u.iter().map(|&i| items[i].min).fold(0.0, f64::max);
    let keep = |u: &Vec<usize>| u.iter().any(|&i| items[i].keep);
    let width = |u: &Vec<usize>| u.iter().map(|&i| items[i].w).fold(0.0, f64::max);
    let g = gap(sw);
    let cols0 = columns(units.iter().map(|u| width(u)).fold(0.0, f64::max), sw, sh, s);
    for step in (0..=20).rev() {
        let t = step as f64 / 20.0;
        // A pulled height is kept as long as anything fits with it.
        let tall: Vec<f64> = units.iter().map(|u| if keep(u) { desired(u) } else { least(u) + t * (desired(u) - least(u)).max(0.0) }).collect();
        // Spieltest i (Loyd: „Links drängt sich alles, die rechte Bildschirmhälfte bleibt fast leer“): first in the usual
        // order, else spread over every column (the one with the most room), else the tallest first.
        let Some(cols) = [Fill::First, Fill::Spread].into_iter().find_map(|how| assign(&cols0, &units, &tall, &|u| width(u), &|u| items[u[0]].part, g, how)) else { continue };
        let mut tall = tall;
        // What a column has left: to the ones cut in it, by how much each lacks (again, for those it fills up).
        for c in &cols {
            for _ in 0..3 {
                let used: f64 = c.units.iter().map(|&k| tall[k]).sum::<f64>() + g * (c.units.len().saturating_sub(1)) as f64;
                let free = c.bottom - c.top - used;
                let lack: f64 = c.units.iter().map(|&k| (desired(&units[k]) - tall[k]).max(0.0)).sum();
                if free < 0.5 || lack < 0.5 {
                    break;
                }
                let give = free.min(lack);
                for &k in &c.units {
                    let l = (desired(&units[k]) - tall[k]).max(0.0);
                    tall[k] += give * l / lack;
                }
            }
        }
        let mut out = BTreeMap::new();
        for c in &cols {
            let mut y = c.top;
            for &k in &c.units {
                for &i in &units[k] {
                    out.insert(items[i].part, (c.x, y, tall[k]));
                }
                y += tall[k] + g;
            }
        }
        out.insert(KNOB, knob(sw, sh, s));
        return Some(out);
    }
    None
}

/// How the units are put into the columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fill {
    /// In the usual order, each into the first column of its regions that holds it.
    First,
    /// In the usual order, each into the column of its regions with the most room left (the small ones still the
    /// strip below the character first).
    Spread,
    /// The tallest first, each into the first column that holds it; in each column again in the usual order.
    Tallest,
}

/// Every column there is room for (region, column), `w` wide: the left side from the left edge, the right side and the
/// top right from the right edge, the strip below the character from its left end. Each from below every game place
/// that reaches into it from above (the knob too) to above the first one that starts in it.
fn columns(w: f64, sw: f64, sh: f64, s: f64) -> Vec<(char, Col)> {
    let g = gap(sw);
    let mut zones = keep_out(sw, sh);
    let (kx, ky, ks) = knob(sw, sh, s);
    zones.push((kx, ky, ks, ks));
    zones.sort_by(|a, b| a.1.total_cmp(&b.1));
    // The strip below the character is the small ones' own: no other column reaches into it.
    let strip = regions(sw, sh).iter().find(|r| r.0 == 'B').map(|r| (r.1, r.2 - g, r.3 - r.1, r.4 - r.2 + 2.0 * g)).unwrap_or_default();
    let span = |x: f64, y0: f64, y1: f64, own: bool| {
        let mut top = y0;
        let mut bottom = y1;
        let mut all = zones.clone();
        if !own {
            all.push(strip);
            all.sort_by(|a, b| a.1.total_cmp(&b.1));
        }
        for z in &all {
            if !(x < z.0 + z.2 && x + w > z.0 && z.1 < bottom && z.1 + z.3 > top) {
                continue;
            }
            if z.1 <= top + 0.5 {
                top = top.max(z.1 + z.3 + g);
            } else {
                bottom = bottom.min(z.1 - g);
            }
        }
        (top, bottom)
    };
    let mut out = Vec::new();
    if w <= 0.0 {
        return out;
    }
    for (r, x0, y0, x1, y1, from_right) in regions(sw, sh) {
        let mut x = if from_right { x1 - w } else { x0 };
        while x >= x0 - 0.01 && x + w <= x1 + 0.01 {
            let (top, bottom) = span(x, y0, y1, r == 'B');
            if bottom - top > 40.0 {
                out.push((r, Col { x, w, top, bottom, units: Vec::new() }));
            }
            x = if from_right { x - w - g } else { x + w + g };
        }
    }
    out
}

/// The units into the columns `cols` (each at its height `tall`); None: one does not fit anywhere.
fn assign(cols: &[(char, Col)], units: &[Vec<usize>], tall: &[f64], width: &dyn Fn(&Vec<usize>) -> f64, lead: &dyn Fn(&Vec<usize>) -> &'static str, g: f64, how: Fill) -> Option<Vec<Col>> {
    let mut cols: Vec<(char, Col)> = cols.to_vec();
    let mut order: Vec<usize> = (0..units.len()).collect();
    if how == Fill::Tallest {
        order.sort_by(|a, b| tall[*b].total_cmp(&tall[*a]));
    }
    let room = |c: &Col| c.bottom - c.top - used(c, tall, g) + g;
    for k in order {
        let (w, h) = (width(&units[k]), tall[k]);
        let fits = |c: &Col| w <= c.w + 0.5 && h <= room(c) + 0.01;
        let regs = region_order(lead(&units[k]));
        // The core ones (mini infos, quest, nothing to miss, boss) stay one below the other on the left, top first.
        let first = regs[0] == 'B' || matches!(lead(&units[k]), "info" | "quest" | "miss" | "boss");
        let ci = if how == Fill::Spread && !first {
            cols.iter().enumerate().filter(|(_, (r, c))| regs[..3].contains(r) && fits(c)).max_by(|a, b| room(&a.1 .1).total_cmp(&room(&b.1 .1))).map(|(i, _)| i)
        } else {
            regs.iter().find_map(|r| cols.iter().position(|(cr, c)| cr == r && fits(c)))
        };
        cols[ci?].1.units.push(k);
    }
    let mut out: Vec<Col> = cols.into_iter().map(|(_, c)| c).filter(|c| !c.units.is_empty()).collect();
    for c in &mut out {
        c.units.sort_unstable();
    }
    Some(out)
}

/// The height a column's units take (with the gaps between and after them).
fn used(c: &Col, tall: &[f64], g: f64) -> f64 {
    c.units.iter().map(|&k| tall[k] + g).sum()
}

/// The arrangement for the overlays `on` of this layout (`plan`).
#[derive(Debug, Clone, Default)]
pub struct Fit {
    /// Each overlay's place (x, y, height) and the knob's.
    pub places: BTreeMap<&'static str, (f64, f64, f64)>,
    /// The UI size used.
    pub scale: f64,
    /// Whether anything fits at all.
    pub ok: bool,
    /// The overlays left out (they did not fit even at the least UI size).
    pub dropped: Vec<&'static str>,
}

/// The least UI size on a screen `sh` logical px tall at Windows' scaling `dpi` (Spieltest i: „nicht unter ca. 75 %
/// effektiv“): 75 % of the size usual on that screen, never more than the one chosen.
pub fn least_scale(sh: f64, dpi: f64, chosen: f64) -> f64 {
    let dpi = dpi.clamp(0.5, 4.0);
    (EFFECTIVE_MIN * first_scale(sh * dpi) / dpi).min(chosen).max(0.5)
}

/// Spieltest i, Loyd's order when not everything fits: more room (`regions`), fairer shares (`arrange`), the whole UI
/// smaller in steps of 8 % down to `least_scale`, only then the least needed overlays left out (`DROP`; never those in
/// `keep` – one just switched on). Nothing fits even then: smaller down to 50 %.
pub fn plan(lay: &Layout, on: &[&'static str], sw: f64, sh: f64, scale: f64, dpi: f64, keep: &[&str]) -> Fit {
    let s0 = scale.clamp(0.5, 2.0);
    let floor = least_scale(sh, dpi, s0);
    let mut on: Vec<&'static str> = on.to_vec();
    let mut dropped = Vec::new();
    loop {
        let mut s = s0;
        loop {
            if let Some(places) = arrange(&wants(lay, &on, s), sw, sh, s) {
                return Fit { places, scale: s, ok: true, dropped };
            }
            if s <= floor + 1e-9 {
                break;
            }
            s = (s * 0.92).max(floor);
        }
        match DROP.iter().find(|p| on.contains(p) && !keep.contains(p)) {
            Some(p) => {
                on.retain(|q| q != p);
                dropped.push(*p);
            }
            None => break,
        }
    }
    let mut s = floor;
    loop {
        if let Some(places) = arrange(&wants(lay, &on, s), sw, sh, s) {
            return Fit { places, scale: s, ok: true, dropped };
        }
        if s <= 0.5 + 1e-9 {
            return Fit { places: BTreeMap::new(), scale: s, ok: false, dropped };
        }
        s = (s * 0.92).max(0.5);
    }
}

/// `plan` at Windows' 100 % with nothing kept, for the places only (the main window's preview, a window's start place).
pub fn arrange_fit(lay: &Layout, on: &[&'static str], sw: f64, sh: f64, scale: f64) -> (BTreeMap<&'static str, (f64, f64, f64)>, f64, bool) {
    let f = plan(lay, on, sw, sh, scale, 1.0, &[]);
    (f.places, f.scale, f.ok)
}

/// Umbau (Loyd: „UI-Größe passend zur Auflösung vorwählen“): the UI size a new install starts with on a screen
/// `sh` logical px tall – Full HD 100 %, 1440p 115 %, 4K at 100 % 160 % (the steps of the panel where they fit).
pub fn first_scale(sh: f64) -> f64 {
    let s = (sh / 1250.0).clamp(1.0, 1.6);
    (s * 20.0).round() / 20.0
}

/// Whether a rect lies in one of the game's places or off the screen.
pub fn in_keep_out(r: (f64, f64, f64, f64), sw: f64, sh: f64) -> bool {
    let off = r.0 < -0.5 || r.1 < -0.5 || r.0 + r.2 > sw + 0.5 || r.1 + r.3 > sh + 0.5;
    off || keep_out(sw, sh).iter().any(|z| hit(r, *z))
}

/// Two rects (x, y, w, h) over each other (edges touching are none).
/// Spieltest k (Loyd: „Das Panel gehört ganz nach rechts. Kästen, deren Platz unter dem Panel liegt, werden nur solange
/// das Panel offen ist links neben dem Panel angezeigt“): of the boxes (part, x, y, w, h; logical px) those under the
/// controls `panel` get a spot left of it – the same height first, else a column further left, else higher or lower –
/// over no other box and on the screen `sw`×`sh`. Their real place stays theirs (the stage draws it dashed).
pub fn aside(boxes: &[(&str, (f64, f64, f64, f64))], panel: (f64, f64, f64, f64), sw: f64, sh: f64, gap: f64) -> Vec<(String, (f64, f64))> {
    let wide = (panel.0 - gap, panel.1, panel.2 + gap, panel.3);
    let mut under: Vec<&(&str, (f64, f64, f64, f64))> = boxes.iter().filter(|(_, r)| hit(*r, wide)).collect();
    under.sort_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
    let mut taken: Vec<(f64, f64, f64, f64)> = boxes.iter().filter(|(_, r)| !hit(*r, wide)).map(|(_, r)| *r).collect();
    // The controls themselves (not `wide`: a box right beside them, `gap` away, would count as over them).
    taken.push(panel);
    let free = |r: (f64, f64, f64, f64), taken: &[(f64, f64, f64, f64)]| {
        r.0 >= 0.0 && r.1 >= 0.0 && r.0 + r.2 <= sw && r.1 + r.3 <= sh && !taken.iter().any(|t| hit((r.0 - gap / 2.0, r.1 - gap / 2.0, r.2 + gap, r.3 + gap), *t))
    };
    let step = parts::GRID;
    let mut out = Vec::new();
    for (p, r) in under {
        let mut at = None;
        'cols: for col in 0..6 {
            let x = panel.0 - gap - r.2 - col as f64 * (r.2 + gap);
            if x < 0.0 {
                break;
            }
            for k in 0..((sh / step) as i32) {
                // 0, +1, −1, +2, −2 … grid steps from its own height.
                let dy = (if k % 2 == 1 { (k + 1) / 2 } else { -(k / 2) }) as f64 * step;
                let c = (x, (r.1 + dy).clamp(0.0, (sh - r.3).max(0.0)), r.2, r.3);
                if free(c, &taken) {
                    at = Some((c.0, c.1));
                    break 'cols;
                }
            }
        }
        let (x, y) = at.unwrap_or(((panel.0 - gap - r.2).max(0.0), r.1));
        taken.push((x, y, r.2, r.3));
        out.push((p.to_string(), (x, y)));
    }
    out
}

pub fn hit(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    let ix = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let iy = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    ix > 0.5 && iy > 0.5
}

/// Spieltest i (Loyd: „Hat ein Overlay gerade nichts zu zeigen, bekommen seine Nachbarn in derselben Spalte seinen
/// Platz“): the overlays at their places `at` (x, y, room; physical or logical px alike) stacked in columns (the same x,
/// one below the other); those `shown` now, what each needs (`need`, the same px; none: its room). A column with one
/// that shows nothing and one that shows but is cut: the ones that show stacked anew from the column's top, the cut
/// ones get the room left (never more than they need), the others keep theirs. The new place and height of each one
/// that changes; the rest stays where it is.
///
/// Spieltest j (Loyd: „Gemmen wächst im Spiel über den Gebiets-Guide“): two sharing one place (campaign and endgame) are
/// one place – it is empty only when neither shows. Never does a box grow over a place where something shows.
pub fn reflow(at: &BTreeMap<String, (f64, f64, f64)>, shown: &dyn Fn(&str) -> bool, need: &dyn Fn(&str) -> Option<f64>, gap: f64) -> BTreeMap<String, (f64, f64, f64)> {
    // The places: those at the same spot together (their names joined by „+“).
    let mut slots: BTreeMap<(i64, i64), (Vec<String>, (f64, f64, f64))> = BTreeMap::new();
    for (p, r) in at {
        let e = slots.entry(((r.0 / 2.0).round() as i64, (r.1 / 2.0).round() as i64)).or_insert((Vec::new(), *r));
        e.0.push(p.clone());
        e.1 .2 = e.1 .2.max(r.2);
    }
    let names: BTreeMap<String, Vec<String>> = slots.values().map(|(ps, _)| (ps.join("+"), ps.clone())).collect();
    let at2: BTreeMap<String, (f64, f64, f64)> = slots.values().map(|(ps, r)| (ps.join("+"), *r)).collect();
    let shown2 = |k: &str| names.get(k).is_some_and(|ps| ps.iter().any(|p| shown(p)));
    let need2 = |k: &str| names.get(k).and_then(|ps| ps.iter().filter(|p| shown(p)).filter_map(|p| need(p)).reduce(f64::max));
    let mut out = BTreeMap::new();
    for (k, r) in reflow_slots(&at2, &shown2, &need2, gap) {
        for p in &names[&k] {
            out.insert(p.clone(), r);
        }
    }
    out
}

fn reflow_slots(at: &BTreeMap<String, (f64, f64, f64)>, shown: &dyn Fn(&str) -> bool, need: &dyn Fn(&str) -> Option<f64>, gap: f64) -> BTreeMap<String, (f64, f64, f64)> {
    let mut out = BTreeMap::new();
    let mut by_x: BTreeMap<i64, Vec<(&String, (f64, f64, f64))>> = BTreeMap::new();
    for (p, r) in at {
        by_x.entry((r.0 / 3.0).round() as i64).or_default().push((p, *r));
    }
    for (_, mut col) in by_x {
        col.sort_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
        // Runs of boxes one below the other (a gap not much more than the usual).
        let mut runs: Vec<Vec<(&String, (f64, f64, f64))>> = Vec::new();
        for b in col {
            match runs.last_mut() {
                Some(run) if run.last().is_some_and(|l| b.1 .1 - (l.1 .1 + l.1 .2) <= gap * 3.0 + 1.0 && b.1 .1 >= l.1 .1 + l.1 .2 - 1.0) => run.push(b),
                _ => runs.push(vec![b]),
            }
        }
        for run in runs {
            let vis: Vec<&(&String, (f64, f64, f64))> = run.iter().filter(|b| shown(b.0)).collect();
            let cut = |b: &(&String, (f64, f64, f64))| need(b.0).is_some_and(|n| n > b.1 .2 + 1.0);
            if vis.len() == run.len() || vis.is_empty() || !vis.iter().any(|b| cut(b)) {
                continue;
            }
            let top = run[0].1 .1;
            let last = run.last().unwrap();
            let bottom = last.1 .1 + last.1 .2;
            let own: f64 = vis.iter().map(|b| b.1 .2).sum::<f64>() + gap * (vis.len() - 1) as f64;
            let mut free = (bottom - top - own).max(0.0);
            let mut tall: Vec<f64> = vis.iter().map(|b| b.1 .2).collect();
            for _ in 0..3 {
                let lack: Vec<f64> = vis.iter().zip(&tall).map(|(b, t)| need(b.0).map_or(0.0, |n| (n - t).max(0.0))).collect();
                let sum: f64 = lack.iter().sum();
                if free < 0.5 || sum < 0.5 {
                    break;
                }
                let give = free.min(sum);
                for (t, l) in tall.iter_mut().zip(&lack) {
                    *t += give * l / sum;
                }
                free -= give;
            }
            let mut y = top;
            for (b, t) in vis.iter().zip(&tall) {
                if (b.1 .1 - y).abs() > 0.5 || (b.1 .2 - t).abs() > 0.5 {
                    out.insert(b.0.clone(), (b.1 .0, y, *t));
                }
                y += t + gap;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spieltest k: a box under the controls stands right beside them (the gap between), at its own height; a second
    /// one there beside it, one column further left – never over the first.
    #[test]
    fn aside_right_beside_the_controls() {
        let panel = (2212.0, 12.0, 336.0, 1416.0);
        let g = gap(2560.0);
        let boxes = [("notes", (2285.0, 730.0, 260.0, 124.0)), ("gear", (2285.0, 864.0, 260.0, 197.0)), ("quest", (15.0, 374.0, 260.0, 242.0))];
        let moved = aside(&boxes, panel, 2560.0, 1440.0, g);
        assert_eq!(moved.len(), 2, "{moved:?}");
        let at = |p: &str| moved.iter().find(|m| m.0 == p).unwrap().1;
        assert_eq!(at("notes"), (2212.0 - g - 260.0, 730.0));
        assert_eq!(at("gear").0, 2212.0 - g - 260.0, "gear below notes, the same column");
        assert!(at("gear").1 >= 730.0 + 124.0, "{:?}", at("gear"));
    }


    /// The screens of Loyd's test (physical px) and Windows' scaling – logical px are what the app lays out in.
    pub fn screens() -> Vec<(&'static str, f64, f64, f64)> {
        let mut out = Vec::new();
        for (name, w, h) in [("1920×1080", 1920.0, 1080.0), ("2560×1440", 2560.0, 1440.0), ("3840×2160", 3840.0, 2160.0)] {
            for (pct, f) in [("100 %", 1.0), ("125 %", 1.25), ("150 %", 1.5)] {
                out.push((Box::leak(format!("{name} {pct}").into_boxed_str()) as &'static str, w / f, h / f, f));
            }
        }
        out
    }

    fn set_layout(set: &str) -> (Layout, Vec<&'static str>) {
        let mut l = Layout { preset: "pro".into(), ..Layout::default() };
        l.apply_set(set);
        let on: Vec<&'static str> = PARTS.iter().copied().filter(|p| l.is_on(p)).collect();
        (l, on)
    }

    /// Every check of Loyd's rule on one result: nothing of two seen at once over each other, nothing in a keep-out zone,
    /// nothing off the screen, nothing under the knob; each overlay at least its core; no gap in a column below a box
    /// cut in it larger than `GAP_MAX`. Returns the problems found.
    pub fn problems(lay: &Layout, m: &BTreeMap<&'static str, (f64, f64, f64)>, s: f64, sw: f64, sh: f64) -> Vec<String> {
        let mut bad = Vec::new();
        let rect = |p: &str| {
            let (x, y, h) = m[p];
            let w = if p == KNOB { h } else { lay.width(p) * s };
            (x, y, w, h)
        };
        let keys: Vec<&&str> = m.keys().collect();
        for (i, a) in keys.iter().enumerate() {
            if in_keep_out(rect(a), sw, sh) {
                bad.push(format!("{a} in einer Schutzzone oder außerhalb"));
            }
            if **a != KNOB && m[**a].2 + 0.5 < core_height(a) * s {
                bad.push(format!("{a} kleiner als sein Kerninhalt ({:.0} < {:.0})", m[**a].2, core_height(a) * s));
            }
            for b in &keys[i + 1..] {
                let both = **a == KNOB || **b == KNOB || together(seen(lay, a), seen(lay, b));
                if both && hit(rect(a), rect(b)) {
                    bad.push(format!("{a} über {b}"));
                }
            }
        }
        // No gap below a box that is cut (Loyd: „keine Lücke größer als X, solange ein Nachbar abgeschnitten ist“):
        // per column (the same x) the room from the last box to the column's end, while one in it gets less than it
        // wants.
        let g = gap(sw);
        let want = wants(lay, &m.keys().copied().filter(|p| *p != KNOB).collect::<Vec<_>>(), s);
        let wanted = |p: &str| want.iter().find(|w| w.part == p).map_or(0.0, |w| w.h);
        let mut cols: BTreeMap<i64, Vec<&str>> = BTreeMap::new();
        for p in m.keys().filter(|p| **p != KNOB) {
            cols.entry((m[*p].0).round() as i64).or_default().push(p);
        }
        let mut zones = keep_out(sw, sh);
        let (kx, ky, ks) = knob(sw, sh, s);
        zones.push((kx, ky, ks, ks));
        // The strip below the character belongs to the small ones (`columns`): it ends the columns above it.
        if let Some(r) = regions(sw, sh).iter().find(|r| r.0 == 'B') {
            zones.push((r.1, r.2 - g, r.3 - r.1, r.4 - r.2 + 2.0 * g));
        }
        for (_, mut col) in cols {
            // One column: boxes one below the other (another place between them – the quest list – starts a new one).
            col.sort_by(|a, b| m[*a].1.total_cmp(&m[*b].1));
            let mut runs: Vec<Vec<&str>> = Vec::new();
            for p in col {
                match runs.last_mut() {
                    Some(r) if m[p].1 - (m[*r.last().unwrap()].1 + m[*r.last().unwrap()].2) <= g * 1.5 => r.push(p),
                    _ => runs.push(vec![p]),
                }
            }
            for run in runs {
                let cut: Vec<&&str> = run.iter().filter(|p| m[**p].2 + 1.0 < wanted(p)).collect();
                if cut.is_empty() {
                    continue;
                }
                let (x, w) = (m[run[0]].0, lay.width(run[0]) * s);
                let end = run.iter().map(|p| m[*p].1 + m[*p].2).fold(0.0, f64::max);
                // The column's end: the next game place or box below it, else the screen's edge.
                let boxes = m.iter().filter(|(p, _)| !run.contains(p)).map(|(p, r)| (r.0, r.1, if *p == KNOB { r.2 } else { lay.width(p) * s }, r.2));
                let floor = zones.iter().copied().chain(boxes).filter(|z| x < z.0 + z.2 && x + w > z.0 && z.1 >= end - 0.5).map(|z| z.1 - g).fold(sh - margin(sw), f64::min);
                if floor - end > GAP_MAX {
                    bad.push(format!("Lücke {:.0} px unter {:?}, obwohl {:?} abgeschnitten ist", floor - end, run, cut));
                }
            }
        }
        bad
    }

    /// Spieltest i: the largest gap allowed below the last box of a column while one in it is cut (logical px).
    const GAP_MAX: f64 = 24.0;

    /// Loyd's test (Spieltest h, point 8, and Spieltest i, F): each set on each screen at each scaling – no two overlays
    /// seen at once over each other, nothing in a keep-out zone, nothing under the knob, nothing off the screen; each
    /// overlay its core whole; no gap while a neighbour is cut; every overlay of the set has a place or is left out
    /// (then told). The UI size a new install would pick there (`first_scale`), made smaller only where needed, never
    /// below `least_scale`.
    #[test]
    fn every_set_on_every_screen_without_overlap() {
        let mut table = Vec::new();
        for set in parts::SETS {
            let (l, on) = set_layout(set);
            for (name, sw, sh, dpi) in screens() {
                let s0 = first_scale(sh);
                let f = plan(&l, &on, sw, sh, s0, dpi, &[]);
                assert!(f.ok, "{set} on {name}: no room");
                for p in &on {
                    assert!(f.places.contains_key(p) || f.dropped.contains(p), "{set} on {name}: {p} has no place");
                }
                assert!(f.scale + 1e-9 >= least_scale(sh, dpi, s0), "{set} on {name}: UI below 75 % ({:.2})", f.scale);
                let bad = problems(&l, &f.places, f.scale, sw, sh);
                assert!(bad.is_empty(), "{set} on {name}: {bad:?}");
                table.push(format!("{set} {name}: UI {:.0} % → {:.0} %, weggelassen {:?}", s0 * 100.0, f.scale * 100.0, f.dropped));
            }
        }
        assert_eq!(table.len(), 27);
    }

    /// Spieltest s (Loyd: „Strg-Zeile in der Tasten-Box, sie darf über nichts wachsen“): the key bar's four lines (measured
    /// with Edge at UI 100 %: 98 px, three lines 80 px) fit its room in every set on every screen; the sets stay without
    /// overlap and off the game's places (the test above, with the new height).
    #[test]
    fn the_key_bar_has_room_for_the_ctrl_line() {
        assert!(core_height("keys") >= 98.0 + 14.0 - 1e-9 && parts::usual_height("keys") >= 112.0 - 1e-9);
        let mut seen = 0;
        for set in parts::SETS {
            let (l, on) = set_layout(set);
            if !on.contains(&"keys") {
                continue;
            }
            for (name, sw, sh, dpi) in screens() {
                let f = plan(&l, &on, sw, sh, first_scale(sh), dpi, &[]);
                if let Some((_, _, h)) = f.places.get("keys") {
                    assert!(*h + 1e-6 >= 98.0 * f.scale, "{set} on {name}: the key bar {h} px < {} px", 98.0 * f.scale);
                    assert!(problems(&l, &f.places, f.scale, sw, sh).is_empty(), "{set} on {name}");
                    seen += 1;
                }
            }
        }
        assert!(seen > 0, "the key bar is in a set");
    }

    /// Other shapes (not in Loyd's test, the HUD hangs on the edges): 21:9 and 16:10 – the same rules hold.
    #[test]
    fn wide_and_tall_screens_too() {
        for set in parts::SETS {
            let (l, on) = set_layout(set);
            for (name, sw, sh) in [("3440×1440", 3440.0, 1440.0), ("2560×1080", 2560.0, 1080.0), ("1920×1200", 1920.0, 1200.0), ("2560×1600", 2560.0, 1600.0)] {
                let f = plan(&l, &on, sw, sh, first_scale(sh), 1.0, &[]);
                assert!(f.ok, "{set} on {name}");
                let bad = problems(&l, &f.places, f.scale, sw, sh);
                assert!(bad.is_empty(), "{set} on {name}: {bad:?}");
            }
        }
    }

    /// The sets that must fit whole: „Einsteiger“ and „Standard“ everywhere, nothing left out.
    #[test]
    fn beginner_and_standard_leave_nothing_out() {
        for set in ["beginner", "standard"] {
            let (l, on) = set_layout(set);
            for (name, sw, sh, dpi) in screens() {
                let f = plan(&l, &on, sw, sh, first_scale(sh), dpi, &[]);
                assert!(f.dropped.is_empty(), "{set} on {name}: {:?}", f.dropped);
            }
        }
    }

    /// The same with every rule on „Immer“ (nothing may share a place) – still nothing over another.
    #[test]
    fn without_sharing_too() {
        for set in parts::SETS {
            let (mut l, on) = set_layout(set);
            for (p, _) in parts::FIT {
                l.set_fit(p, false);
            }
            for (name, sw, sh, dpi) in screens() {
                let f = plan(&l, &on, sw, sh, first_scale(sh), dpi, &[]);
                assert!(f.ok, "{set} on {name}");
                assert!(problems(&l, &f.places, f.scale, sw, sh).is_empty(), "{set} on {name}: {:?}", problems(&l, &f.places, f.scale, sw, sh));
            }
        }
    }

    /// Sharing only campaign with endgame; the endgame shares the quest's place; the boss never shares.
    #[test]
    fn only_never_seen_together_share() {
        let l = Layout { preset: "pro".into(), ..Layout::default() };
        assert!(!together(seen(&l, "quest"), seen(&l, "endgame")));
        assert!(together(seen(&l, "boss"), seen(&l, "quest")) && together(seen(&l, "gems"), seen(&l, "egplan")));
        let (l, on) = set_layout("standard");
        let (m, _, _) = arrange_fit(&l, &on, 2560.0, 1440.0, 1.15);
        assert_eq!((m["quest"].0, m["quest"].1), (m["endgame"].0, m["endgame"].1), "the endgame where the quest is");
        let mut solo = l.clone();
        solo.set_fit("quest", false);
        let (m2, _, _) = arrange_fit(&solo, &on, 2560.0, 1440.0, 1.15);
        assert_ne!((m2["quest"].0, m2["quest"].1), (m2["endgame"].0, m2["endgame"].1), "quest „Immer“: both may show – apart");
    }

    /// Point 12: the UI size by the screen – Full HD 100 %, 1440p 115 %, 4K 160 %; never below 75 % of it.
    #[test]
    fn the_ui_size_by_the_screen() {
        assert_eq!(first_scale(1080.0), 1.0);
        assert_eq!(first_scale(720.0), 1.0);
        assert_eq!(first_scale(1440.0), 1.15);
        assert_eq!(first_scale(2160.0), 1.6);
        assert!((least_scale(1440.0, 1.0, 1.15) - 0.8625).abs() < 1e-9, "1440p: 75 % of 115 %");
        assert!((least_scale(864.0, 1.25, 1.0) - 0.6).abs() < 1e-9, "Full HD at 125 %: 60 % look like 75 % at 100 %");
        assert_eq!(least_scale(1440.0, 1.0, 0.8), 0.8, "a smaller size chosen by hand stays the least");
    }

    /// The regions never reach into a keep-out zone at their columns (on every screen): the left and right side, the
    /// strip below the character.
    #[test]
    fn the_room_is_outside_the_games_places() {
        for (name, sw, sh, _) in screens() {
            let (l, on) = set_layout("all");
            let f = plan(&l, &on, sw, sh, first_scale(sh), 1.0, &[]);
            for (p, (x, y, h)) in &f.places {
                let w = if *p == KNOB { *h } else { l.width(p) * f.scale };
                assert!(!in_keep_out((*x, *y, w, *h), sw, sh), "{p} on {name}");
            }
        }
    }

    /// Spieltest i, the game's places on Loyd's screenshots (2560×1440): the values above the orbs, the quest list, the
    /// minimap are kept out; the strip below the character and the right side under the quest list are room.
    #[test]
    fn the_zones_fit_loyds_screenshots() {
        let (sw, sh) = (2560.0, 1440.0);
        // „Leben 485/485“ (80…260 × 1085…1145) and „Mana 355/355“ (2300…2480 × 1085…1145).
        assert!(in_keep_out((80.0, 1085.0, 180.0, 60.0), sw, sh) && in_keep_out((2300.0, 1085.0, 180.0, 60.0), sw, sh));
        // The quest list's longest line (1960…2495 × 620…670), the minimap (2230…2545 × 85…300).
        assert!(in_keep_out((1960.0, 620.0, 535.0, 50.0), sw, sh) && in_keep_out((2230.0, 85.0, 315.0, 215.0), sw, sh));
        // The buffs (0…420 × 0…112), the flasks (320…520 × 1240…1440), the skills (1910…2245 × 1265…1430).
        assert!(in_keep_out((0.0, 0.0, 420.0, 110.0), sw, sh) && in_keep_out((320.0, 1240.0, 200.0, 200.0), sw, sh) && in_keep_out((1910.0, 1265.0, 335.0, 165.0), sw, sh));
        // Free: the right side under the quest list, the strip below the character, the left side.
        assert!(!in_keep_out((1900.0, 760.0, 300.0, 280.0), sw, sh), "right under the quest list");
        assert!(!in_keep_out((900.0, 1225.0, 300.0, 160.0), sw, sh), "below the character");
        assert!(!in_keep_out((20.0, 200.0, 300.0, 850.0), sw, sh), "left side");
        // Loyd's „Leiste“ in i-3 (2070…2370 × 990…1110) lay over „Mana“: now it may not.
        assert!(in_keep_out((2070.0, 990.0, 300.0, 120.0), sw, sh));
    }

    /// Spieltest i (Loyd: „Nichts unter den eigenen loyd.gg-Knopf“): nothing of ours on the knob, in every set.
    #[test]
    fn nothing_under_the_knob() {
        for set in parts::SETS {
            let (l, on) = set_layout(set);
            for (name, sw, sh, dpi) in screens() {
                let f = plan(&l, &on, sw, sh, first_scale(sh), dpi, &[]);
                let (kx, ky, ks) = f.places[KNOB];
                for (p, (x, y, h)) in f.places.iter().filter(|(p, _)| **p != KNOB) {
                    assert!(!hit((*x, *y, l.width(p) * f.scale, *h), (kx, ky, ks, ks)), "{set} {name}: {p}");
                }
            }
        }
    }

    /// Spieltest i: when not everything fits, the least needed go first (never quest, build, gems, boss, mini infos),
    /// and one just switched on is never left out.
    #[test]
    fn the_least_needed_go_first() {
        let (l, on) = set_layout("all");
        // A small screen: Full HD at 150 %.
        let f = plan(&l, &on, 1280.0, 720.0, 1.0, 1.5, &[]);
        assert!(f.ok);
        for p in &f.dropped {
            assert!(DROP.contains(p), "{p}");
        }
        for p in ["quest", "build", "gems", "boss", "info"] {
            assert!(!f.dropped.contains(&p), "{p} is never left out");
        }
        if let Some(first) = f.dropped.first() {
            assert_eq!(*first, "cheat", "the Spickzettel first");
            let kept = plan(&l, &on, 1280.0, 720.0, 1.0, 1.5, &["cheat"]);
            assert!(!kept.dropped.contains(&"cheat") && kept.places.contains_key("cheat"), "switched on: it stays");
        }
    }

    /// Spieltest i (Loyd: „Dein Build bekommt riesig viel Höhe, trotzdem ist unten abgeschnitten“): every overlay gets
    /// the same share of what it wants above its core – the build never all it wants while another one has only its core.
    #[test]
    fn fair_shares() {
        let (l, on) = set_layout("standard");
        let f = plan(&l, &on, 2560.0, 1440.0, 1.15, 1.0, &[]);
        let s = f.scale;
        let w = wants(&l, &on, s);
        let share = |p: &str| {
            let x = w.iter().find(|x| x.part == p).unwrap();
            if x.h - x.min < 1.0 { 1.0 } else { (f.places[p].2 - x.min) / (x.h - x.min) }
        };
        let least = on.iter().filter(|p| f.places.contains_key(**p)).map(|p| share(p)).fold(1.0, f64::min);
        assert!(share("build") <= least + 0.35 || least > 0.95, "build {:.2}, least {least:.2}", share("build"));
    }

    /// Spieltest i, C (Loyd: „Hat ein Overlay gerade nichts zu zeigen, bekommen seine Nachbarn in derselben Spalte
    /// seinen Platz“): the quest, nothing to miss, a boss that is cut – the boss moves up and gets the room; nothing else
    /// changes; nothing changes while no one is cut.
    #[test]
    fn a_neighbour_gets_the_room() {
        let mut at = BTreeMap::new();
        at.insert("quest".to_string(), (20.0, 200.0, 300.0));
        at.insert("miss".to_string(), (20.0, 510.0, 150.0));
        at.insert("boss".to_string(), (20.0, 670.0, 200.0));
        at.insert("build".to_string(), (330.0, 120.0, 600.0));
        let need = |p: &str| match p {
            "boss" => Some(330.0),
            _ => Some(100.0),
        };
        let r = reflow(&at, &|p| p != "miss", &need, 10.0);
        assert_eq!(r.len(), 1, "{r:?}");
        let (x, y, h) = r["boss"];
        assert_eq!((x, y), (20.0, 510.0), "up into the empty place");
        assert!((h - 330.0).abs() < 0.6, "as tall as it needs ({h}), within the column");
        assert!(y + h <= 870.0 + 0.5);
        let none = reflow(&at, &|p| p != "miss", &|_| Some(100.0), 10.0);
        assert!(none.is_empty(), "no one cut: nothing moves");
        assert!(reflow(&at, &|_| true, &need, 10.0).is_empty(), "all shown: as placed");
    }

    /// Spieltest j (Loyd: „Bei Alles wächst Gemmen im Spiel über den Gebiets-Guide“): the endgame plan shares the guide's
    /// place and does not show in the campaign – its place is not empty, the gems above must not grow into it.
    #[test]
    fn a_shared_place_is_not_empty() {
        let mut at = BTreeMap::new();
        at.insert("gems".to_string(), (561.0, 130.0, 430.0));
        at.insert("map".to_string(), (561.0, 570.0, 120.0));
        at.insert("egplan".to_string(), (561.0, 570.0, 120.0));
        at.insert("times".to_string(), (561.0, 700.0, 250.0));
        let need = |p: &str| if p == "gems" { Some(1100.0) } else { Some(100.0) };
        let r = reflow(&at, &|p| p != "egplan", &need, 10.0);
        assert!(r.is_empty(), "nothing moves: {r:?}");
        // Neither shows (an empty guide in a map's town): then the gems may take it.
        let r = reflow(&at, &|p| p == "gems" || p == "times", &need, 10.0);
        assert!(r.contains_key("gems") && !r.contains_key("map"));
    }

    /// Spieltest j, F (Loyd: „Kein Kasten wird im Spiel jemals länger als sein zugewiesener Platz“): the game view after
    /// „Fertig“ for every set on every screen – in the campaign (the endgame ones away), in town (boss, nothing to miss
    /// away), in a map (the campaign ones away), each with long content (every box wants far more than its room) and with
    /// some boxes empty. After the neighbours took the empty places: no two shown over each other, none in a game place.
    #[test]
    fn the_game_view_never_overlaps() {
        for set in parts::SETS {
            let (l, on) = set_layout(set);
            for (name, sw, sh, dpi) in screens() {
                let f = plan(&l, &on, sw, sh, first_scale(sh), dpi, &[]);
                let at: BTreeMap<String, (f64, f64, f64)> = f.places.iter().filter(|(p, _)| **p != KNOB).map(|(p, r)| (p.to_string(), *r)).collect();
                let views: [(&str, &dyn Fn(&str) -> bool); 4] = [
                    ("Kampagne", &|p: &str| seen(&l, p) != Seen::Endgame),
                    ("Stadt", &|p: &str| seen(&l, p) != Seen::Endgame && p != "boss" && p != "miss"),
                    ("Karte", &|p: &str| seen(&l, p) != Seen::Campaign),
                    ("leer", &|p: &str| seen(&l, p) != Seen::Endgame && !matches!(p, "miss" | "gear" | "notes" | "cheat")),
                ];
                for (view, shown) in views {
                    let r = reflow(&at, shown, &|_| Some(4000.0), gap(sw));
                    let now = |p: &str| r.get(p).copied().unwrap_or(at[p]);
                    let rect = |p: &str| {
                        let (x, y, h) = now(p);
                        (x, y, l.width(p) * f.scale, h)
                    };
                    let vis: Vec<&String> = at.keys().filter(|p| shown(p)).collect();
                    for (i, a) in vis.iter().enumerate() {
                        assert!(!in_keep_out(rect(a), sw, sh), "{set} {name} {view}: {a} in a game place");
                        for b in &vis[i + 1..] {
                            assert!(!hit(rect(a), rect(b)), "{set} {name} {view}: {a} over {b}");
                        }
                    }
                }
            }
        }
    }

    /// Point 5 (Loyd: „Aus heißt aus“): an overlay that is off gives its content to no other box – gems, plan, race,
    /// endgame plan, glossary, the build's buttons, the XP; of the hints only the notices the app needs.
    #[test]
    fn off_means_off() {
        let page = include_str!("page.html");
        for s in ["const apart = (p) => !!PART;", "const gemsApart = () => true;", "const barHasBuild = () => !!PART && PART !== \"bar\";", "!a.town && !a.hideout && !PART ? xpNote("] {
            assert!(page.contains(s), "{s}");
        }
        assert_eq!(page.matches(" must\" id=\"").count(), 4, "PoE2 not found, update, message, the card's undo");
        assert!(page.contains("lay.notesIn === PART && (PART === \"notes\" || el.classList.contains(\"must\"))"));
    }

    /// Point 10: one hint at a time – a needed notice first; a tip 12 s, once per start, the next 45 s later.
    #[test]
    fn one_hint_at_a_time() {
        let page = include_str!("page.html");
        assert!(page.contains("const HINT_SHOW = 12000, HINT_GAP = 45000, hintSeen = {};"));
        assert!(page.contains("for (const el of els) el.classList.toggle(\"hwait\", el !== pick);") && page.contains(".card > .hwait { display: none !important; }"));
        assert!(page.contains("    oneHint();\n"), "called where the window decides what it shows");
    }

    /// Point 9: a layout from before 2.3.0 with places of its own asks once; a new one does not; the answer is kept.
    #[test]
    fn the_update_asks_once() {
        let dir = std::env::temp_dir().join(format!("loyd-places-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join(parts::FILE), r#"{"preset":"pro","on":{},"places":{"quest":[120,180]}}"#).unwrap();
        let l = Layout::load(&dir, true);
        assert!(l.tidy_ask && l.v == 3);
        std::fs::write(dir.join(parts::FILE), r#"{"preset":"pro","on":{},"places":{}}"#).unwrap();
        assert!(!Layout::load(&dir, true).tidy_ask, "nothing moved: nothing to ask");
        std::fs::write(dir.join(parts::FILE), r#"{"preset":"pro","v":3,"tidy_ask":false,"places":{"quest":[1,2]}}"#).unwrap();
        assert!(!Layout::load(&dir, true).tidy_ask, "answered: never again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// For the pictures: every set on every screen as JSON – `LOYD_PLACES_OUT=<file> cargo test … export -- --ignored`.
    #[test]
    #[ignore]
    fn export_places() {
        let Ok(out) = std::env::var("LOYD_PLACES_OUT") else { return };
        let mut all = Vec::new();
        for set in parts::SETS {
            let (l, on) = set_layout(set);
            for (name, sw, sh, dpi) in screens() {
                let s0 = first_scale(sh);
                let f = plan(&l, &on, sw, sh, s0, dpi, &[]);
                let w = wants(&l, &f.places.keys().copied().filter(|p| *p != KNOB).collect::<Vec<_>>(), f.scale);
                let boxes: Vec<serde_json::Value> = f
                    .places
                    .iter()
                    .map(|(p, (x, y, h))| {
                        let ww = w.iter().find(|x| x.part == *p);
                        serde_json::json!({ "p": p, "x": x, "y": y, "w": if *p == KNOB { *h } else { l.width(p) * f.scale }, "h": h, "seen": format!("{:?}", seen(&l, p)),
                            "core": if *p == KNOB { *h } else { core_height(p) * f.scale }, "want": ww.map_or(*h, |x| x.h) })
                    })
                    .collect();
                let bad = problems(&l, &f.places, f.scale, sw, sh);
                all.push(serde_json::json!({ "set": set, "screen": name, "sw": sw, "sh": sh, "dpi": dpi, "ui0": s0, "ui": f.scale, "least": least_scale(sh, dpi, s0), "ok": f.ok, "dropped": f.dropped, "problems": bad, "boxes": boxes }));
            }
        }
        let zones: Vec<serde_json::Value> = KEEP_OUT.iter().map(|z| serde_json::json!({ "n": z.0 })).collect();
        let screens_z: Vec<serde_json::Value> = screens()
            .iter()
            .map(|(name, sw, sh, _)| serde_json::json!({ "screen": name, "zones": keep_out(*sw, *sh).iter().map(|z| serde_json::json!([z.0, z.1, z.2, z.3])).collect::<Vec<_>>(), "regions": regions(*sw, *sh).iter().map(|r| serde_json::json!([r.0.to_string(), r.1, r.2, r.3, r.4])).collect::<Vec<_>>() }))
            .collect();
        std::fs::write(out, serde_json::to_string(&serde_json::json!({ "zones": zones, "screens": screens_z, "all": all })).unwrap()).unwrap();
    }
}
