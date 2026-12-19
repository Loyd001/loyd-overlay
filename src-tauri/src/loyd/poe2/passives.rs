//! 2.2.0: the passive points a character has, from the game's own log (Client.txt only, never the
//! game's memory): `Successfully allocated passive skill id: minion_offence21_, name: …` and
//! `Successfully unallocated passive skill id: …` (parser.rs `Event::Passive`).
//!
//! Whose points: the lines name no character, and neither does the login (our own log of
//! 07.12.2024: after `Async connecting to …login…` come `Connecting to instance server`,
//! `Generating level …` – no name). The only lines with the character's name are its level up
//! (`: Name (Klasse) hat Stufe N erreicht.`) and its death. So a session (login to login) is
//! counted for a character only when such a line of it (not of a party member) is in that very
//! session – before or after the points; until then they wait, and a session without one counts
//! for nobody: better nothing than wrong (2.2.0i counted other characters' and old sessions').
//!
//! Counted net: per point id the last word (allocated, or taken back); each id once.
//!
//! What it cannot know: points allocated while the app did not see the log – so the count is a lower
//! bound, and "free" is never claimed from it, only "not free" (the level's points all spent).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::builds::{Build, Progress};

/// 2.2.0i's file (counted wrongly – not read any more, only to undo its ticks once, `undo_old`).
pub const OLD_FILE: &str = "poe2-passives.json";
pub const FILE: &str = "poe2-passives-2.json";
/// "Warnung bei Punkten neben dem Build": on unless "false".
pub const WARN_KEY: &str = "loyd.poe2.offBuild";

/// One character's points: allocated (`on`) and taken back (`off`), net – an id in one of them only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    pub on: BTreeSet<String>,
    pub off: BTreeSet<String>,
}

impl Seen {
    /// The point's last word. Returns whether anything changed.
    pub fn apply(&mut self, id: &str, on: bool) -> bool {
        let (to, from) = if on { (&mut self.on, &mut self.off) } else { (&mut self.off, &mut self.on) };
        let a = from.remove(id);
        to.insert(id.to_string()) || a
    }
}

/// Per character.
pub type Points = BTreeMap<String, Seen>;

/// An Ascendancy point (its id says so: "AscendancyWitch1Notable7").
pub fn is_asc(id: &str) -> bool {
    id.starts_with("Ascendancy")
}

/// Points of the big tree seen allocated (net).
pub fn main_count(set: &BTreeSet<String>) -> usize {
    set.iter().filter(|i| !is_asc(i)).count()
}

/// Ascendancy points seen allocated (net).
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

/// The build's progress from the log's net points: `log_on`/`log_off` anew (the build's points and
/// Ascendancy steps by their game ids), and the trials the Ascendancy points show (2 per trial).
/// Returns whether anything changed.
pub fn refresh(b: &Build, p: &mut Progress, seen: &Seen) -> bool {
    let key_of = |id: &str| -> Vec<String> {
        if is_asc(id) {
            b.asc_steps.iter().enumerate().filter(|(_, a)| a.id.and_then(|n| super::buildfile::asc_game_id(b, n)).as_deref() == Some(id)).map(|(i, _)| format!("x:{i}")).collect()
        } else {
            b.nodes.iter().filter(|n| node_game_id(&n.id).as_deref() == Some(id)).map(|n| format!("n:{}", n.id)).collect()
        }
    };
    let on: BTreeSet<String> = seen.on.iter().flat_map(|i| key_of(i)).collect();
    let off: BTreeSet<String> = seen.off.iter().flat_map(|i| key_of(i)).filter(|k| !on.contains(k)).collect();
    let mut changed = p.log_on != on || p.log_off != off;
    p.log_on = on;
    p.log_off = off;
    let trials = asc_count(&seen.on).div_ceil(2).min(4) as u32;
    for t in 1..=trials {
        changed |= p.trials_done.insert(t);
    }
    changed
}

/// "Passivpunkt frei" may be said: the level gives more points than were seen spent (the quests give
/// more – never said "not free" because of them). Seen nothing: as before (by the level).
pub fn may_be_free(seen: Option<&Seen>, level: u32) -> bool {
    match seen {
        Some(s) if !s.on.is_empty() => level.saturating_sub(1) as usize > main_count(&s.on),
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

/// The login line (or the game's start): a session ends there.
pub fn is_login(line: &str) -> bool {
    line.contains("***** LOG FILE OPENING *****") || super::parser::message(line).is_some_and(super::parser::is_char_select)
}

/// 2.2.0 (first start): the log back to the last login – after it the passive lines and the lines
/// that may name the character (level up, death: messages starting ": "), in file order. `pieces`
/// come newest first (tail.rs `scan_back`). Returns them and whether the login was found.
pub fn since_login(pieces: &[Vec<String>]) -> (Vec<String>, bool) {
    let mut out: Vec<String> = Vec::new();
    for piece in pieces {
        let at = piece.iter().rposition(|l| is_login(l));
        let from = at.map_or(0, |i| i + 1);
        let mut part: Vec<String> = piece[from..]
            .iter()
            .filter(|l| l.contains(super::parser::ALLOCATED) || l.contains(super::parser::UNALLOCATED) || super::parser::message(l).is_some_and(|m| m.starts_with(": ")))
            .cloned()
            .collect();
        part.append(&mut out);
        out = part;
        if at.is_some() {
            return (out, true);
        }
    }
    (out, false)
}

/// 2.2.0i's ticks undone once: it ticked the build's points and Ascendancy steps by hand-tick keys
/// for every point in its file (other characters' and old sessions' too) and counted trials from
/// them. Those keys go; trials past the first go (the first comes back from the Ascendancy's name).
pub fn undo_old(b: &Build, p: &mut Progress, old: &BTreeSet<String>) -> bool {
    let mut changed = false;
    for id in old {
        if is_asc(id) {
            for (i, a) in b.asc_steps.iter().enumerate() {
                if a.id.and_then(|n| super::buildfile::asc_game_id(b, n)).as_deref() == Some(id.as_str()) {
                    changed |= p.ticked.remove(&format!("x:{i}"));
                    changed |= p.unticked.remove(&format!("x:{i}"));
                }
            }
        } else {
            for n in b.nodes.iter().filter(|n| node_game_id(&n.id).as_deref() == Some(id.as_str())) {
                changed |= p.ticked.remove(&format!("n:{}", n.id));
                changed |= p.unticked.remove(&format!("n:{}", n.id));
            }
        }
    }
    if !old.is_empty() {
        let before = p.trials_done.len();
        p.trials_done.retain(|t| *t <= 1);
        changed |= p.trials_done.len() != before;
    }
    changed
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
    fn net_points_move_the_build_on_and_back() {
        let bs = all();
        let b = bs.get("minion-army-infernalist").unwrap();
        let mut p = Progress::default();
        let mut seen = Seen::default();
        let first = &b.nodes[0];
        let id = node_game_id(&first.id).expect("a game id");
        assert!(on_way(b, &id));
        // Respec: allocated, taken back, allocated again – once, allocated.
        assert!(seen.apply(&id, true));
        assert!(seen.apply(&id, false));
        assert!(seen.apply(&id, true));
        assert!(!seen.apply(&id, true), "the same again: nothing new");
        assert_eq!((seen.on.len(), seen.off.len()), (1, 0));
        refresh(b, &mut p, &seen);
        assert!(b.done(&p, &format!("n:{}", first.id), 1), "allocated: done");
        seen.apply(&id, false);
        refresh(b, &mut p, &seen);
        assert!(!b.done(&p, &format!("n:{}", first.id), 50), "taken back: not done, whatever the level");
        assert!(p.ticked.is_empty(), "never a hand tick");
        // By hand first.
        p.ticked.insert(format!("n:{}", first.id));
        assert!(b.done(&p, &format!("n:{}", first.id), 1));
        assert!(!on_way(b, "some_other_point99"));
        // Ascendancy: the first trial's two points – trial 1 done, the next is trial 2.
        let way = super::super::buildfile::asc_way(b);
        assert!(way.len() >= 4 && way.iter().all(|i| is_asc(i)));
        let mut q = Progress::default();
        let mut s = Seen::default();
        for id in &way[..2] {
            s.apply(id, true);
        }
        refresh(b, &mut q, &s);
        assert_eq!(q.trials_done, BTreeSet::from([1]));
        assert!(builds::Build::asc_taken(&q, 0), "the first Ascendancy step");
        assert_eq!(b.next_asc(&q).map(|t| t.0), Some(2), "Aszendenz 2 next (Loyd: 2.2.0i said 3)");
    }

    #[test]
    fn free_is_never_claimed_wrongly() {
        let mut s = Seen::default();
        assert!(may_be_free(None, 10), "nothing seen: as before");
        for i in 0..27 {
            s.apply(&format!("p{i}"), true);
        }
        s.apply("AscendancyWitch1Small7", true);
        assert_eq!(main_count(&s.on), 27);
        assert!(!may_be_free(Some(&s), 28), "level 28: 27 points – all spent (Loyd: „Fertigkeitspunkte: 0“)");
        assert!(may_be_free(Some(&s), 29));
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
        let new = vec![l("Successfully unallocated passive skill id: a1, name: b"), l(": Lyra (Hexe) hat Stufe 3 erreicht."), l("Tile hash: 1"), l("Successfully allocated passive skill id: a2, name: c")];
        let (lines, found) = since_login(&[new.clone(), old]);
        assert!(found);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines[0].contains("allocated passive skill id: a1") && lines[3].contains("a2") && lines[2].contains("Lyra"), "in file order");
        assert!(!lines.iter().any(|l| l.contains("old1") || l.contains("Tile")), "nothing before the login, nothing else");
        let (lines, found) = since_login(&[new]);
        assert!(!found && lines.len() == 3);
    }

    #[test]
    fn the_old_ticks_go() {
        let bs = all();
        let b = bs.get("minion-army-infernalist").unwrap();
        let mut p = Progress::default();
        let id = node_game_id(&b.nodes[60].id).unwrap();
        p.ticked.insert(format!("n:{}", b.nodes[60].id));
        p.ticked.insert("g:1".into());
        p.trials_done.extend([1, 2, 3]);
        assert!(undo_old(b, &mut p, &BTreeSet::from([id])));
        assert_eq!(p.ticked, BTreeSet::from(["g:1".to_string()]), "only the log's");
        assert_eq!(p.trials_done, BTreeSet::from([1]));
    }
}
