//! Umbau (2.3.0, Loyd, 20.12.: „Jedes Overlay hat seinen eigenen festen Platz. Wer es einschaltet, sieht es sofort am
//! richtigen Platz – ohne Überlappung, ohne Verschieben. Verschieben nur, wenn man es selbst will.“): where the overlays
//! stand. A pure calculation on the game's screen in logical px (the same in the app, the main window's preview and the
//! test), as parts of the screen – it fits 1920×1080 to 3840×2160 at 100 to 150 % alike.
//!
//! - **Keep-out zones** (`KEEP_OUT`): the game's own places – buffs top left, the area's name top middle, the middle of
//!   the game (the character), the minimap top right, the quest list right, life orb and flasks, XP bar and menu, skills
//!   and mana orb. Nothing of ours is placed there.
//! - **Room** (`regions`): the left third under the buffs, a strip right under the quest list and above the skills, a
//!   small box top right between the area's name and the minimap, a narrow strip right beside the middle.
//! - **One place per overlay, never two seen at once over each other**: an overlay of the campaign and one of the endgame
//!   („Nur wenn passend“ – exactly one of them shows) may share a place; nothing else does (`Seen`, `together`).
//! - **Too little room** (Full HD with „Alles“, 150 %): the long ones get shorter first (they scroll inside), then the
//!   whole overlay a little smaller (`arrange_fit`, the UI size in steps of 8 %, at least 50 %).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::BTreeMap;

use super::parts::{self, Layout, KNOB, PARTS, TALL_MIN, WIDTH};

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

/// The game's own places (x, y, w, h as parts of the screen; PoE2 at 16:9 and 16:10). Nothing of ours is placed there.
pub const KEEP_OUT: [(&str, f64, f64, f64, f64); 8] = [
    ("Buff-Leiste", 0.0, 0.0, 0.26, 0.065),
    ("Gebietsname", 0.30, 0.0, 0.40, 0.20),
    ("Spielmitte", 1.0 / 3.0, 0.0, 1.0 / 3.0, 1.0),
    ("Minikarte", 0.80, 0.0, 0.20, 0.30),
    ("Quest-Liste", 0.76, 0.25, 0.24, 0.42),
    ("Lebenskugel und Fläschchen", 0.0, 0.79, 0.31, 0.21),
    ("Erfahrung und Menü", 0.31, 0.92, 0.31, 0.08),
    ("Fertigkeiten und Manakugel", 0.62, 0.79, 0.38, 0.21),
];

/// The keep-out zones on a screen `sw`×`sh` (x, y, w, h).
pub fn keep_out(sw: f64, sh: f64) -> Vec<(f64, f64, f64, f64)> {
    KEEP_OUT.iter().map(|(_, x, y, w, h)| (x * sw, y * sh, w * sw, h * sh)).collect()
}

/// The gap between two overlays and the margin at the screen's edge.
pub fn gap(sw: f64) -> f64 {
    (sw * 0.004).max(8.0)
}

fn margin(sw: f64) -> f64 {
    (sw * 0.006).max(8.0)
}

/// Where overlays may stand (x0, y0, x1, y1): L the left third under the buffs, R under the quest list above the skills,
/// T top right between the area's name and the minimap, S beside the middle on the right.
pub fn regions(sw: f64, sh: f64) -> [(char, f64, f64, f64, f64); 4] {
    let (g, m) = (gap(sw), margin(sw));
    [
        ('L', m, 0.065 * sh + g, sw / 3.0 - g, 0.79 * sh - g),
        ('R', 2.0 * sw / 3.0 + g, 0.67 * sh + g, sw - m, 0.79 * sh - g),
        ('T', 0.70 * sw + g, m, 0.80 * sw - g, 0.25 * sh - g),
        ('S', 2.0 * sw / 3.0 + g, 0.25 * sh + g, 0.76 * sw - g, 0.67 * sh - g),
    ]
}

/// One overlay to place: its width and the height it wants (logical px, the UI size in), the least it may get (more
/// scrolls inside), whether it keeps its height longest (a pulled height, „Groß“), and when it is seen.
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

/// Small ones that also fit the strips beside the game's controls.
fn region_order(part: &str) -> [char; 4] {
    match part {
        "xp" | "race" | "bar" | "keys" => ['R', 'L', 'T', 'S'],
        "watch" => ['T', 'R', 'L', 'S'],
        _ => ['L', 'S', 'R', 'T'],
    }
}

/// Small ones never get shorter (their one line would be cut).
const FIXED: [&str; 6] = ["info", "xp", "race", "bar", "keys", "watch"];

/// What each overlay that is `on` wants with this layout and the UI size `s`: its width, its usual height (a pulled
/// height wins), never shorter than `TALL_MIN` (the small ones never shorter at all).
pub fn wants(lay: &Layout, on: &[&'static str], s: f64) -> Vec<Want> {
    let s = s.clamp(0.5, 2.0);
    on.iter()
        .filter(|p| PARTS.contains(p))
        .map(|p| {
            let h = lay.tall.get(*p).map_or(parts::usual_height(p) * s, |t| t * s);
            let min = if FIXED.contains(p) { h } else { h.min(TALL_MIN * s) };
            Want { part: p, w: lay.width(p) * s, h, min, keep: lay.keeps(p), seen: seen(lay, p) }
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

/// Every overlay `items` on the screen `sw`×`sh` (logical px) with the UI size `s`, never two seen at once over each
/// other, none in a keep-out zone, all on the screen: each place (x, y, height). The knob top left. None: it does not fit
/// even with the long ones at their least height.
pub fn arrange(items: &[Want], sw: f64, sh: f64, s: f64) -> Option<BTreeMap<&'static str, (f64, f64, f64)>> {
    let units = units(items);
    let desired = |u: &Vec<usize>| u.iter().map(|&i| items[i].h).fold(0.0, f64::max);
    let least = |u: &Vec<usize>| u.iter().map(|&i| items[i].min).fold(0.0, f64::max);
    let keep = |u: &Vec<usize>| u.iter().any(|&i| items[i].keep);
    let width = |u: &Vec<usize>| u.iter().map(|&i| items[i].w).fold(0.0, f64::max);
    let mut factor = vec![1.0_f64; units.len()];
    for _ in 0..200 {
        let tall: Vec<f64> = units.iter().enumerate().map(|(k, u)| (desired(u) * factor[k]).max(least(u))).collect();
        if let Some(at) = place(&units, &tall, &|u| width(u), &|u| items[u[0]].part, sw, sh, s) {
            let mut out = BTreeMap::new();
            for (k, u) in units.iter().enumerate() {
                for &i in u {
                    out.insert(items[i].part, (at[k].0, at[k].1, tall[k]));
                }
            }
            let (m, g) = (margin(sw), gap(sw));
            out.insert(KNOB, (m, 0.065 * sh + g, parts::knob_size() * s.clamp(0.5, 2.0)));
            return Some(out);
        }
        // Shorter: the long ones first (guide, gear, gems …), the quest last; pulled heights only when nothing else can.
        let pick = |kept: bool| {
            parts::SHRINKS.iter().find_map(|group| {
                (0..units.len())
                    .filter(|&k| keep(&units[k]) == kept && tall[k] > least(&units[k]) + 1.0 && units[k].iter().any(|&i| group.contains(&items[i].part)))
                    .max_by(|&a, &b| tall[a].total_cmp(&tall[b]))
            })
        };
        let k = pick(false).or_else(|| pick(true)).or_else(|| (0..units.len()).filter(|&k| tall[k] > least(&units[k]) + 1.0).max_by(|&a, &b| tall[a].total_cmp(&tall[b])));
        match k {
            Some(k) => factor[k] *= 0.9,
            None => return None,
        }
    }
    None
}

/// Puts every unit (in this order) into the first column of its regions that still holds it; a new column beside the
/// last one when there is room. The left third's first column starts below the knob. None: one did not fit.
fn place(units: &[Vec<usize>], tall: &[f64], width: &dyn Fn(&Vec<usize>) -> f64, lead: &dyn Fn(&Vec<usize>) -> &'static str, sw: f64, sh: f64, s: f64) -> Option<Vec<(f64, f64)>> {
    let g = gap(sw);
    let regs = regions(sw, sh);
    let zones = keep_out(sw, sh);
    // A column from x, w wide, in a region from y0 to y1: below every game place that reaches into it from above, above
    // every one that starts in it (the area's name reaches into the left third's top right).
    let span = |x: f64, w: f64, y0: f64, y1: f64| {
        let mut top = y0;
        let mut bottom = y1;
        for z in zones.iter().filter(|z| x < z.0 + z.2 && x + w > z.0 && z.1 < y1 && z.1 + z.3 > y0) {
            if z.1 <= top {
                top = top.max(z.1 + z.3 + g);
            } else {
                bottom = bottom.min(z.1 - g);
            }
        }
        (top, bottom)
    };
    // Per region its columns: (x, width, next free y, bottom).
    let mut cols: BTreeMap<char, Vec<(f64, f64, f64, f64)>> = BTreeMap::new();
    let (lx, ly, ly1) = (regs[0].1, regs[0].2, regs[0].4);
    let w0 = WIDTH * s.clamp(0.5, 2.0);
    let (t0, b0) = span(lx, w0, ly, ly1);
    cols.insert('L', vec![(lx, w0, t0 + parts::knob_size() * s.clamp(0.5, 2.0) + g, b0)]);
    let mut at = Vec::with_capacity(units.len());
    for (k, u) in units.iter().enumerate() {
        let (w, h) = (width(u), tall[k]);
        let mut done = None;
        for r in region_order(lead(u)) {
            let Some(&(_, x0, y0, x1, y1)) = regs.iter().find(|q| q.0 == r) else { continue };
            let list = cols.entry(r).or_default();
            if let Some(c) = list.iter_mut().find(|c| w <= c.1 + 0.5 && c.2 + h <= c.3) {
                done = Some((c.0, c.2));
                c.2 += h + g;
                break;
            }
            let x = list.last().map_or(x0, |c| c.0 + c.1 + g);
            let (top, bottom) = span(x, w, y0, y1);
            if x + w <= x1 && top + h <= bottom {
                done = Some((x, top));
                list.push((x, w, top + h + g, bottom));
                break;
            }
        }
        at.push(done?);
    }
    Some(at)
}

/// `arrange` for the overlays `on` of this layout; too little room: the whole overlay a little smaller (the UI size in
/// steps of 8 %, never below 50 %). The places, the UI size used, whether it fits at all.
pub fn arrange_fit(lay: &Layout, on: &[&'static str], sw: f64, sh: f64, scale: f64) -> (BTreeMap<&'static str, (f64, f64, f64)>, f64, bool) {
    let mut s = scale.clamp(0.5, 2.0);
    loop {
        if let Some(m) = arrange(&wants(lay, on, s), sw, sh, s) {
            return (m, s, true);
        }
        if s <= 0.5 + 1e-9 {
            return (BTreeMap::new(), s, false);
        }
        s = (s * 0.92).max(0.5);
    }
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
pub fn hit(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    let ix = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let iy = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    ix > 0.5 && iy > 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The screens of Loyd's test (physical px) and Windows' scaling – logical px are what the app lays out in.
    pub fn screens() -> Vec<(&'static str, f64, f64)> {
        let mut out = Vec::new();
        for (name, w, h) in [("1920×1080", 1920.0, 1080.0), ("2560×1440", 2560.0, 1440.0), ("3840×2160", 3840.0, 2160.0)] {
            for (pct, f) in [("100 %", 1.0), ("125 %", 1.25), ("150 %", 1.5)] {
                out.push((Box::leak(format!("{name} {pct}").into_boxed_str()) as &'static str, w / f, h / f));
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
    /// nothing off the screen. Returns the problems found.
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
            for b in &keys[i + 1..] {
                let both = **a == KNOB || **b == KNOB || together(seen(lay, a), seen(lay, b));
                if both && hit(rect(a), rect(b)) {
                    bad.push(format!("{a} über {b}"));
                }
            }
        }
        bad
    }

    /// Loyd's test (point 8): each set on each screen at each scaling – no two overlays seen at once over each other,
    /// nothing in a keep-out zone, nothing off the screen; every overlay of the set has a place. The UI size a new
    /// install would pick there (`first_scale`), made smaller only where needed.
    #[test]
    fn every_set_on_every_screen_without_overlap() {
        let mut table = Vec::new();
        for set in parts::SETS {
            let (l, on) = set_layout(set);
            for (name, sw, sh) in screens() {
                let s0 = first_scale(sh);
                let (m, s, ok) = arrange_fit(&l, &on, sw, sh, s0);
                assert!(ok, "{set} on {name}: no room even at 50 %");
                for p in &on {
                    assert!(m.contains_key(p), "{set} on {name}: {p} has no place");
                }
                let bad = problems(&l, &m, s, sw, sh);
                assert!(bad.is_empty(), "{set} on {name}: {bad:?}");
                table.push(format!("{set} {name}: UI {:.0} % → {:.0} %", s0 * 100.0, s * 100.0));
            }
        }
        assert_eq!(table.len(), 27);
    }

    /// The same with every rule on „Immer“ (nothing may share a place) – still nothing over another.
    #[test]
    fn without_sharing_too() {
        for set in parts::SETS {
            let (mut l, on) = set_layout(set);
            for (p, _) in parts::FIT {
                l.set_fit(p, false);
            }
            for (name, sw, sh) in screens() {
                let (m, s, ok) = arrange_fit(&l, &on, sw, sh, first_scale(sh));
                assert!(ok, "{set} on {name}");
                assert!(problems(&l, &m, s, sw, sh).is_empty(), "{set} on {name}");
            }
        }
    }

    /// Sharing only campaign with endgame; the endgame shares the quest's place; the boss never shares.
    #[test]
    fn only_never_seen_together_share() {
        let l = Layout { preset: "pro".into(), ..Layout::default() };
        assert!(!together(seen(&l, "quest"), seen(&l, "endgame")));
        assert!(together(seen(&l, "boss"), seen(&l, "quest")) && together(seen(&l, "gems"), seen(&l, "egplan")));
        let (l, on) = set_layout("all");
        let (m, _, _) = arrange_fit(&l, &on, 2560.0, 1440.0, 1.15);
        assert_eq!((m["quest"].0, m["quest"].1), (m["endgame"].0, m["endgame"].1), "the endgame where the quest is");
        let mut solo = l.clone();
        solo.set_fit("quest", false);
        let (m2, _, _) = arrange_fit(&solo, &on, 2560.0, 1440.0, 1.15);
        assert_ne!((m2["quest"].0, m2["quest"].1), (m2["endgame"].0, m2["endgame"].1), "quest „Immer“: both may show – apart");
    }

    /// Point 12: the UI size by the screen – Full HD 100 %, 1440p 115 %, 4K 160 %.
    #[test]
    fn the_ui_size_by_the_screen() {
        assert_eq!(first_scale(1080.0), 1.0);
        assert_eq!(first_scale(720.0), 1.0);
        assert_eq!(first_scale(1440.0), 1.15);
        assert_eq!(first_scale(2160.0), 1.6);
    }

    /// The regions never reach into a keep-out zone (on every screen) – the left third's top right excepted, where the
    /// area's name reaches in (its columns start below it, `place`).
    #[test]
    fn the_room_is_outside_the_games_places() {
        for (name, sw, sh) in screens() {
            for (r, x0, y0, x1, y1) in regions(sw, sh) {
                let y0 = if r == 'L' && x1 > 0.30 * sw { 0.20 * sh + gap(sw) } else { y0 };
                assert!(!in_keep_out((x0, y0, x1 - x0, y1 - y0), sw, sh), "{r} on {name}");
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

    /// For the pictures (u9-…): every set on every screen as JSON – `LOYD_PLACES_OUT=<file> cargo test … export -- --ignored`.
    #[test]
    #[ignore]
    fn export_places() {
        let Ok(out) = std::env::var("LOYD_PLACES_OUT") else { return };
        let mut all = Vec::new();
        for set in parts::SETS {
            let (l, on) = set_layout(set);
            for (name, sw, sh) in screens() {
                let (m, s, ok) = arrange_fit(&l, &on, sw, sh, first_scale(sh));
                let boxes: Vec<serde_json::Value> = m
                    .iter()
                    .map(|(p, (x, y, h))| serde_json::json!({ "p": p, "x": x, "y": y, "w": if *p == KNOB { *h } else { l.width(p) * s }, "h": h, "seen": format!("{:?}", seen(&l, p)) }))
                    .collect();
                all.push(serde_json::json!({ "set": set, "screen": name, "sw": sw, "sh": sh, "ui": s, "ok": ok, "boxes": boxes }));
            }
        }
        let zones: Vec<serde_json::Value> = KEEP_OUT.iter().map(|(n, x, y, w, h)| serde_json::json!({ "n": n, "x": x, "y": y, "w": w, "h": h })).collect();
        std::fs::write(out, serde_json::to_string(&serde_json::json!({ "zones": zones, "all": all })).unwrap()).unwrap();
    }
}
