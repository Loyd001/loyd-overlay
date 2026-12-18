//! 2.2.0: the passive points a character has, from the game's own log (Client.txt only, never the
//! game's memory): `Successfully allocated passive skill id: minion_offence21_, name: …` and
//! `Successfully unallocated passive skill id: …` (parser.rs `Event::Passive`). The lines name no
//! character – they belong to the one logged in.
//!
//! What the app does with them (mod.rs): the build's next point moves on by itself once it is
//! allocated (ticking by hand stays), the Ascendancy points likewise, "Passivpunkt frei" is not
//! said when the level's points are all spent, and a point off the build's way can be warned about
//! (Settings → Path of Exile 2, `WARN_KEY`).
//!
//! What it cannot know: points allocated while the app did not see the log (before its first start
//! further back than the last login, or with the app closed) – so the count is a lower bound and
//! "free" is never claimed from it, only "not free" (the level's points are all spent).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};

use super::builds::{Build, Progress};

/// Per character: the points' game ids seen allocated (and not taken back).
pub type Points = BTreeMap<String, BTreeSet<String>>;

pub const FILE: &str = "poe2-passives.json";
/// "Warnung bei Punkten neben dem Build": on unless "false".
pub const WARN_KEY: &str = "loyd.poe2.offBuild";

/// An Ascendancy point (its id says so: "AscendancyWitch1Notable7").
pub fn is_asc(id: &str) -> bool {
    id.starts_with("Ascendancy")
}

/// Points of the big tree seen allocated.
pub fn main_count(set: &BTreeSet<String>) -> usize {
    set.iter().filter(|i| !is_asc(i)).count()
}

/// Ascendancy points seen allocated.
pub fn asc_count(set: &BTreeSet<String>) -> usize {
    set.iter().filter(|i| is_asc(i)).count()
}

/// A build point's game id (builds.json's number → GGG's id, build-ids.json).
pub fn node_game_id(number: &str) -> Option<String> {
    super::buildfile::passive_game_id(number)
}

/// The point is on the build's way: one of its points, or a point of the way to its Ascendancy
/// points (the same way the Build Planner file has).
pub fn on_way(b: &Build, id: &str) -> bool {
    if is_asc(id) {
        return super::buildfile::asc_way(b).iter().any(|x| x == id);
    }
    b.nodes.iter().any(|n| node_game_id(&n.id).as_deref() == Some(id))
}

/// The build's progress with the log's points in it: a point allocated is ticked, one taken back
/// is not done; Ascendancy points likewise, and the trials their number shows (2 points each).
/// Returns whether anything changed.
pub fn sync(b: &Build, p: &mut Progress, id: &str, on: bool, set: &BTreeSet<String>) -> bool {
    let mut changed = false;
    let mut mark = |key: String, on: bool| {
        if on {
            changed |= p.ticked.insert(key.clone());
            changed |= p.unticked.remove(&key);
        } else {
            changed |= p.ticked.remove(&key);
            changed |= p.unticked.insert(key);
        }
    };
    if is_asc(id) {
        for (i, a) in b.asc_steps.iter().enumerate() {
            if a.id.and_then(|n| super::buildfile::asc_game_id(b, n)).as_deref() == Some(id) {
                mark(format!("x:{i}"), on);
            }
        }
        // Two points per trial: that many trials are done at least.
        let trials = asc_count(set).div_ceil(2) as u32;
        for t in 1..=trials.min(4) {
            changed |= p.trials_done.insert(t);
        }
    } else {
        for n in b.nodes.iter().filter(|n| node_game_id(&n.id).as_deref() == Some(id)) {
            mark(format!("n:{}", n.id), on);
        }
    }
    changed
}

/// "Passivpunkt frei" may be said: the level gives more points than were seen spent (the quests give
/// more – never said "not free" because of them). Seen nothing: as before (by the level).
pub fn may_be_free(set: Option<&BTreeSet<String>>, level: u32) -> bool {
    match set {
        Some(s) if !s.is_empty() => level.saturating_sub(1) as usize > main_count(s),
        _ => true,
    }
}

/// The warning for a point off the build's way, in `lang` (the point's name as the game wrote it).
pub fn off_way_note(name: &str, lang: &str) -> String {
    let n = name.trim();
    match (lang, n.is_empty()) {
        ("en", false) => format!("⚠️ „{n}“ is not part of your build – want to take it back?"),
        ("en", true) => "⚠️ This point is not part of your build – want to take it back?".into(),
        ("fr", false) => format!("⚠️ « {n} » ne fait pas partie de ton build – tu veux le retirer ?"),
        ("fr", true) => "⚠️ Ce point ne fait pas partie de ton build – tu veux le retirer ?".into(),
        (_, false) => format!("⚠️ „{n}“ gehört nicht zu deinem Build – willst du ihn zurücknehmen?"),
        (_, true) => "⚠️ Dieser Punkt gehört nicht zu deinem Build – willst du ihn zurücknehmen?".into(),
    }
}

/// 2.2.0 (first start): the log back to the last login – the passive lines after it, in file order.
/// `pieces` come newest first (tail.rs `scan_back`); stops at the login. Returns the lines and
/// whether the login was found.
pub fn since_login(pieces: &[Vec<String>]) -> (Vec<String>, bool) {
    let mut out: Vec<String> = Vec::new();
    for piece in pieces {
        let at = piece.iter().rposition(|l| l.contains("***** LOG FILE OPENING *****") || super::parser::message(l).is_some_and(super::parser::is_char_select));
        let from = at.map_or(0, |i| i + 1);
        let mut part: Vec<String> = piece[from..].iter().filter(|l| l.contains(super::parser::ALLOCATED) || l.contains(super::parser::UNALLOCATED)).cloned().collect();
        part.append(&mut out);
        out = part;
        if at.is_some() {
            return (out, true);
        }
    }
    (out, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loyd::poe2::builds;

    fn all() -> builds::Builds {
        let fields: builds::Fields = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        builds::Builds::parse(builds::BUILT_IN, &fields).unwrap()
    }

    #[test]
    fn allocated_points_move_the_build_on_and_back() {
        let bs = all();
        let b = bs.get("minion-army-infernalist").unwrap();
        let mut p = Progress::default();
        let mut set = BTreeSet::new();
        let first = &b.nodes[0];
        let id = node_game_id(&first.id).expect("a game id");
        assert!(on_way(b, &id));
        set.insert(id.clone());
        assert!(sync(b, &mut p, &id, true, &set));
        assert!(b.done(&p, &format!("n:{}", first.id), 1), "allocated: done");
        set.remove(&id);
        assert!(sync(b, &mut p, &id, false, &set));
        assert!(!b.done(&p, &format!("n:{}", first.id), 50), "taken back: not done, whatever the level");
        assert!(!on_way(b, "some_other_point99"));
        // Ascendancy: Vassal of K'Tash (trial 1) and the point before it – trial 1 done, the step taken.
        let way = super::super::buildfile::asc_way(b);
        assert!(way.len() >= 2 && way.iter().all(|i| is_asc(i)));
        for id in &way[..2] {
            set.insert(id.clone());
            sync(b, &mut p, id, true, &set);
        }
        assert!(p.trials_done.contains(&1) && !p.trials_done.contains(&2));
        assert!(builds::Build::asc_taken(&p, 0), "the first Ascendancy step");
        assert!(on_way(b, &way[1]) && !on_way(b, "AscendancyWitch1Notable99"));
    }

    #[test]
    fn free_is_never_claimed_wrongly() {
        let mut set = BTreeSet::new();
        assert!(may_be_free(None, 10), "nothing seen: as before");
        for i in 0..27 {
            set.insert(format!("p{i}"));
        }
        set.insert("AscendancyWitch1Small7".into());
        assert_eq!(main_count(&set), 27);
        assert!(!may_be_free(Some(&set), 28), "level 28: 27 points – all spent (Loyd: „Fertigkeitspunkte: 0“)");
        assert!(may_be_free(Some(&set), 29));
    }

    #[test]
    fn notes_in_three_languages() {
        assert!(off_way_note("Unbarmherzige Gefallene", "de").contains("„Unbarmherzige Gefallene“ gehört nicht zu deinem Build"));
        assert!(off_way_note("", "en").contains("not part of your build"));
        assert!(off_way_note("x", "fr").contains("ne fait pas partie"));
    }

    #[test]
    fn back_to_the_last_login_only() {
        let l = |m: &str| format!("2026/12/18 20:00:00 1 2 [INFO Client 1] {m}");
        let old = vec![l("Successfully allocated passive skill id: old1, name: a"), l("Async connecting to mil.login.pathofexile2.com:21270"), l("Successfully allocated passive skill id: a1, name: b")];
        let new = vec![l("Successfully unallocated passive skill id: a1, name: b"), l(": Lyra (Hexe) hat Stufe 3 erreicht."), l("Successfully allocated passive skill id: a2, name: c")];
        let (lines, found) = since_login(&[new.clone(), old]);
        assert!(found);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[0].contains("allocated passive skill id: a1") && lines[2].contains("a2"), "in file order");
        assert!(!lines.iter().any(|l| l.contains("old1")), "nothing before the login");
        let (lines, found) = since_login(&[new]);
        assert!(!found && lines.len() == 2);
    }
}
