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

/// 2.4.0 (tree 1.0.1): a point one sets, by the tree the app has. The campaign's 19 free rewards are in the game's tree
/// since 1.0.1 and are none – and an id we do not know may be one of them: neither counted nor "not in your build".
pub fn is_point(id: &str) -> bool {
    super::buildfile::point_of(id).is_some()
}

/// Points of the big tree seen allocated (net).
pub fn main_count(set: &BTreeSet<String>) -> usize {
    set.iter().filter(|i| !is_asc(i) && is_point(i)).count()
}

/// Ascendancy points seen allocated (net). 2.3.1: without the free ones (`buildfile::ASC_FREE`).
/// 2.4.0: nor one the game took away (1.0.1: the Stormweaver's „Shaper of Winter“).
pub fn asc_count(set: &BTreeSet<String>) -> usize {
    set.iter().filter(|i| is_asc(i) && is_point(i) && !super::buildfile::ASC_FREE.contains(&i.as_str())).count()
}

/// A build point's game id (builds.json's number → GGG's id, build-ids.json).
pub fn node_game_id(number: &str) -> Option<String> {
    super::buildfile::passive_game_id(number)
}

/// The point is on the build's way: one of its points, or a point of the way to its Ascendancy
/// points (the same way the Build Planner file has).
pub fn on_way(b: &Build, id: &str) -> bool {
    if is_asc(id) {
        // 2.2.0l (Loyd: „Loyaler Höllenhund“ before „K'Tashs Vasall“): the order is the player's – a small point of the
        // build's own Ascendancy or one of its notables is never „off the build“, whatever came first.
        if super::buildfile::asc_way(b).iter().any(|x| x == id) {
            return true;
        }
        let own = super::buildfile::asc_internal(b).is_some_and(|k| of_asc(id, k));
        let steps: Vec<String> = b.asc_steps.iter().filter_map(|a| a.id.and_then(|n| super::buildfile::asc_game_id(b, n))).collect();
        return own && (!id.contains("Notable") || steps.iter().any(|x| x == id));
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
    // 2.2.0l: the Ascendancy points spent (net) – the free ones are the trials' minus these.
    let spent = asc_count(&seen.on) as u32;
    changed |= p.asc_spent != spent;
    p.asc_spent = spent;
    // 2.2.0m: which ones – the next point is the build's way's first one not among them.
    let mut asc_on: BTreeSet<String> = seen.on.iter().filter(|i| is_asc(i)).cloned().collect();
    // 2.3.1: a free one comes with the Ascendancy – never the next point to take.
    if !asc_on.is_empty() {
        asc_on.extend(super::buildfile::asc_way(b).into_iter().filter(|i| super::buildfile::ASC_FREE.contains(&i.as_str())));
    }
    changed |= p.asc_on != asc_on;
    p.asc_on = asc_on;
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

/// 2.2.0l: the point belongs to the Ascendancy with this internal key ("AscendancyWitch1Notable10" is "Witch1"'s;
/// "AscendancyWitch10…" would not be).
pub fn of_asc(id: &str, internal: &str) -> bool {
    id.strip_prefix("Ascendancy").and_then(|r| r.strip_prefix(internal)).is_some_and(|r| r.chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
}

/// 2.2.0l: an allocated/taken back line of this Ascendancy: (id, allocated). The id names the Ascendancy, so these
/// lines are this character's in any session (Loyd: „Aszendenz-Zeilen sind sicher zuzuordnen“).
pub fn asc_line(line: &str, internal: &str) -> Option<(String, bool)> {
    let (rest, on) = if let Some(p) = line.find(super::parser::ALLOCATED) {
        (&line[p + super::parser::ALLOCATED.len()..], true)
    } else {
        let p = line.find(super::parser::UNALLOCATED)?;
        (&line[p + super::parser::UNALLOCATED.len()..], false)
    };
    let id = rest.split(',').next()?.trim();
    of_asc(id, internal).then(|| (id.to_string(), on))
}

/// 2.2.0l: what the whole log is read back for: a login (a session ends), a name leveling up or dying, a point of
/// this Ascendancy.
#[derive(Debug, Clone, PartialEq)]
pub enum AscMark {
    Login,
    Name(String),
    /// The point, allocated or taken back, and the line's time (ms; 0: none in the line).
    Point(String, bool, i64),
}

pub fn asc_mark(patterns: &super::parser::Patterns, line: &str, internal: &str) -> Option<AscMark> {
    if line.contains("Ascendancy") {
        return asc_line(line, internal).map(|(i, on)| AscMark::Point(i, on, super::parser::line_time(line).unwrap_or(0)));
    }
    if is_login(line) {
        return Some(AscMark::Login);
    }
    if !super::parser::message(line).is_some_and(|m| m.starts_with(": ")) {
        return None;
    }
    match super::parser::parse_line(patterns, line)? {
        super::parser::Event::LevelUp { name, .. } | super::parser::Event::Death { name } if !name.is_empty() => Some(AscMark::Name(name)),
        _ => None,
    }
}

/// 2.2.0l: the whole log's word on this Ascendancy's points for `who`, net: `pieces` newest first (tail.rs
/// `scan_back`), each in file order. The id names the Ascendancy, so a session counts – unless it names another of
/// the app's characters (`others`) and not `who`: then it is theirs (two characters of the same Ascendancy).
/// The last word per point counts.
/// 2.2.0m (Loyd: „nur Zeilen ab dem ersten Auftauchen dieses Charakters bzw. ab PoE2 1.0“): sessions before the one in
/// which `who` first levels up or dies don't count, nor points of lines before `since` (the 1.0 launch; 0: no limit).
pub fn asc_net(pieces: &[Vec<AscMark>], who: &str, others: &BTreeSet<String>, since: i64) -> Seen {
    let mut seen = Seen::default();
    let mut session: Vec<(String, bool)> = Vec::new();
    let (mut mine, mut theirs, mut met) = (false, false, false);
    let mut end = |session: &mut Vec<(String, bool)>, mine: bool, theirs: bool, seen: &mut Seen| {
        met |= mine;
        if met && (mine || !theirs) {
            for (id, on) in session.iter() {
                seen.apply(id, *on);
            }
        }
        session.clear();
    };
    for m in pieces.iter().rev().flatten() {
        match m {
            AscMark::Login => {
                end(&mut session, mine, theirs, &mut seen);
                (mine, theirs) = (false, false);
            }
            AscMark::Name(n) => {
                mine |= n == who;
                theirs |= others.contains(n);
            }
            AscMark::Point(id, on, at) => {
                if since == 0 || *at >= since {
                    session.push((id.clone(), *on));
                }
            }
        }
    }
    end(&mut session, mine, theirs, &mut seen);
    seen
}

/// 2.2.0l: a character's points with the Ascendancy part from the whole log (`scan`), the words seen live while it
/// was read (`during`) on top; other Ascendancies' points go (they were never this character's).
pub fn with_asc(mut seen: Seen, internal: &str, scan: &Seen, during: &[(String, bool)]) -> Seen {
    seen.on.retain(|i| !is_asc(i));
    seen.off.retain(|i| !is_asc(i));
    for i in &scan.on {
        seen.apply(i, true);
    }
    for i in &scan.off {
        seen.apply(i, false);
    }
    for (i, on) in during.iter().filter(|(i, _)| of_asc(i, internal)) {
        seen.apply(i, *on);
    }
    seen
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

    /// 2.2.0l (Loyd's Client.txt, 12.12., an earlier session: „Successfully allocated passive skill id:
    /// AscendancyWitch1Notable10, name: Loyaler Höllenhund“ – the build's second, the first never taken): the whole log's
    /// Ascendancy lines count, net, in any order; the next is the build's first not taken; no warning for the order.
    #[test]
    fn ascendancy_from_earlier_sessions_in_any_order() {
        let bs = all();
        let b = bs.get("minion-army-infernalist").unwrap();
        let key = super::super::buildfile::asc_internal(b).expect("Infernalist");
        assert_eq!(key, "Witch1");
        let id_of = |n: u32| super::super::buildfile::asc_game_id(b, n).unwrap();
        assert_eq!(id_of(17754), "AscendancyWitch1Notable10", "Loyaler Höllenhund, as in Loyd's log");
        let vassal = id_of(13174);
        // Only this Ascendancy's lines: another one's, a number that merely starts alike, other points – never.
        let line = |w: &str, id: &str| format!("2026/12/12 20:01:02 123 abc [INFO Client 1] {w} passive skill id: {id}, name: X");
        assert_eq!(asc_line(&line("Successfully allocated", "AscendancyWitch1Notable10"), key), Some(("AscendancyWitch1Notable10".into(), true)));
        assert_eq!(asc_line(&line("Successfully unallocated", "AscendancyWitch1Small3"), key), Some(("AscendancyWitch1Small3".into(), false)));
        assert_eq!(asc_line(&line("Successfully allocated", "AscendancyWitch2Notable1"), key), None);
        assert_eq!(asc_line(&line("Successfully allocated", "AscendancyWitch10Notable1"), key), None);
        assert_eq!(asc_line(&line("Successfully allocated", "minion_offence21_"), key), None);
        // The log read back: the newest piece first. The old session (12.12.) has the hound and its way; a later one
        // nothing of the Ascendancy.
        let hound_way: Vec<String> = super::super::buildfile::asc_way(b).into_iter().filter(|i| i.contains("Small")).take(1).chain([id_of(17754)]).collect();
        let old: Vec<AscMark> = [AscMark::Login, AscMark::Name("Loydtwitchtv".into())].into_iter().chain(hound_way.iter().map(|i| AscMark::Point(i.clone(), true, 0))).collect();
        let newer: Vec<AscMark> = vec![AscMark::Login, AscMark::Name("Loydtwitchtv".into())];
        let others = BTreeSet::from(["Zweitchar".to_string()]);
        let scan = asc_net(&[newer.clone(), old.clone()], "Loydtwitchtv", &others, 0);
        assert!(scan.on.contains("AscendancyWitch1Notable10"), "his session counts");
        // A session of his other Infernalist: not his.
        let other: Vec<AscMark> = vec![AscMark::Login, AscMark::Name("Zweitchar".into()), AscMark::Point(vassal.clone(), true, 0)];
        assert!(!asc_net(&[newer.clone(), other.clone(), old.clone()], "Loydtwitchtv", &others, 0).on.contains(&vassal));
        // A party member leveling up in his session (not one of the app's characters): still his.
        let party: Vec<AscMark> = vec![AscMark::Login, AscMark::Name("Fremder".into()), AscMark::Point(vassal.clone(), true, 0)];
        // (2.2.0m: after his first appearance – a session before it is not his.)
        assert!(asc_net(&[party.clone(), newer.clone()], "Loydtwitchtv", &others, 0).on.contains(&vassal));
        assert!(!asc_net(&[newer, party], "Loydtwitchtv", &others, 0).on.contains(&vassal), "before he first appears: not his");
        // The marks from real lines.
        let pats = super::super::parser::Patterns::default_set();
        let line_ms = super::super::parser::line_time(&line("x", "y")).unwrap_or(0);
        assert_eq!(asc_mark(&pats, &line("Successfully allocated", "AscendancyWitch1Notable10"), key), Some(AscMark::Point("AscendancyWitch1Notable10".into(), true, line_ms)));
        assert_eq!(asc_mark(&pats, "2026/12/18 20:00:00 1 2 [INFO Client 1] : Loydtwitchtv (Infernalistin) hat Stufe 28 erreicht.", key), Some(AscMark::Name("Loydtwitchtv".into())));
        assert_eq!(asc_mark(&pats, "2026/12/18 20:00:00 1 2 [INFO Client 1] Async connecting to mil.login.pathofexile2.com:21270", key), Some(AscMark::Login));
        // This session's points (none of the Ascendancy) and an Ascendancy point wrongly kept from another one: gone.
        let mut now = Seen::default();
        now.apply("minion_offence21_", true);
        now.apply("AscendancyWitch2Notable1", true);
        let seen = with_asc(now, key, &scan, &[]);
        assert!(seen.on.contains("minion_offence21_") && !seen.on.contains("AscendancyWitch2Notable1"));
        let mut p = Progress::default();
        refresh(b, &mut p, &seen);
        assert_eq!(p.trials_done, BTreeSet::from([1]), "two points: the first trial");
        // 25.12.2026: the hound is the build's fourth point now.
        let at = |n: u32| b.asc_steps.iter().position(|a| a.id == Some(n)).unwrap();
        assert!(builds::Build::asc_taken(&p, at(17754)) && !builds::Build::asc_taken(&p, at(13174)), "the hound taken, the vassal not");
        let next = b.next_asc(&p).expect("a next one");
        assert_eq!(next.1[0].get("de"), Some("Vasall von K'Tash"), "the build's first not taken – not „Verändertes Fleisch“");
        assert_eq!(b.asc_open(&p).0, 0, "both points spent: none free");
        // Another order is no mistake: the hound and its way are on the build's way.
        assert!(seen.on.iter().filter(|i| is_asc(i)).all(|i| on_way(b, i)));
        assert!(!on_way(b, "AscendancyWitch1Notable999"), "a notable the build does not have still is");
        // The next trial: two more points – the vassal is the one to take now.
        let mut q = p.clone();
        q.trials_done.insert(2);
        let (points, open) = b.asc_open(&q);
        assert_eq!((points, open.first().copied()), (2, Some(0)));
        // Taken back (a live word while the log was read): the hound is not taken any more, it comes after the vassal.
        let back = with_asc(seen.clone(), key, &scan, &[("AscendancyWitch1Notable10".into(), false)]);
        let mut r = Progress::default();
        refresh(b, &mut r, &back);
        assert!(!builds::Build::asc_taken(&r, 1));
        // The vassal allocated later: the next is the second („Verändertes Fleisch“, 25.12.2026).
        let mut later = back.clone();
        later.apply(&vassal, true);
        later.apply("AscendancyWitch1Notable10", true);
        refresh(b, &mut r, &later);
        assert_eq!(b.next_asc(&r).map(|n| n.0), Some(2));
    }

    /// 2.2.0m (Loyd's test of 2.2.0l, 19.12. 17:20: „Du hast 1 Aszendenzpunkt! Nimm jetzt: Verändertes Fleisch“, the game
    /// showing 0 points): his Client.txt as it is – the Early Access of 2024 with taken-back points, his character first
    /// on 08.12., on 12.12. after the 1.0 launch AscendancyWitch1Small5 (Zauberschaden), Small10 (Kreaturenleben),
    /// Notable10 (Loyaler Höllenhund). The next by the build's way is its first point not allocated: the small
    /// „Kreaturenschaden“ (Small7) on the way to „Vasall von K'Tash“ – no number of points, no hand tick counts.
    #[test]
    fn loyds_three_points_none_free() {
        let bs = all();
        let b = bs.get("minion-army-infernalist").unwrap();
        let key = "Witch1";
        let pats = super::super::parser::Patterns::default_set();
        let l = |t: &str, m: &str| format!("{t} 123456 abc [INFO Client 1] {m}");
        let lines = vec![
            l("2024/12/07 00:35:28", "***** LOG FILE OPENING *****"),
            l("2024/12/07 01:10:00", ": Altchar (Hexe) hat Stufe 40 erreicht."),
            l("2024/12/07 01:11:00", "Successfully allocated passive skill id: AscendancyWitch1Notable7, name: Vasall"),
            l("2024/12/07 01:12:00", "Successfully unallocated passive skill id: AscendancyWitch1Notable7, name: Vasall"),
            l("2024/12/07 01:13:00", "Successfully allocated passive skill id: AscendancyWitch1Notable4, name: Fleisch"),
            l("2026/12/08 00:30:00", "Async connecting to mil.login.pathofexile2.com:21270"),
            l("2026/12/08 00:30:59", ": Loydtwitchtv (Hexe) hat Stufe 2 erreicht."),
            l("2026/12/12 05:00:00", "Async connecting to mil.login.pathofexile2.com:21270"),
            l("2026/12/12 05:04:26", ": Loydtwitchtv (Infernalistin) hat Stufe 27 erreicht."),
            l("2026/12/12 05:15:14", "Successfully allocated passive skill id: AscendancyWitch1Small5, name: Zauberschaden"),
            l("2026/12/12 05:19:05", "Successfully allocated passive skill id: AscendancyWitch1Small10, name: Kreaturenleben"),
            l("2026/12/12 05:19:08", "Successfully allocated passive skill id: AscendancyWitch1Notable10, name: Loyaler Höllenhund"),
            l("2026/12/19 17:00:00", "Async connecting to mil.login.pathofexile2.com:21270"),
            l("2026/12/19 17:05:00", ": Loydtwitchtv (Infernalistin) hat Stufe 28 erreicht."),
        ];
        let marks: Vec<AscMark> = lines.iter().filter_map(|x| asc_mark(&pats, x, key)).collect();
        let launch = crate::loyd::live::LAUNCH_AT.unwrap_or(0);
        let scan = asc_net(&[marks], "Loydtwitchtv", &BTreeSet::new(), launch);
        assert_eq!(scan.on, BTreeSet::from(["AscendancyWitch1Small5".to_string(), "AscendancyWitch1Small10".into(), "AscendancyWitch1Notable10".into()]), "only his three of 12.12.");
        assert!(scan.off.is_empty(), "the Early Access lines (before him and before 1.0) never count");
        let seen = with_asc(Seen::default(), key, &scan, &[]);
        let mut p = Progress::default();
        // A hand tick on the vassal from an earlier version: the log decides, not the tick.
        p.ticked.insert("x:0".into());
        p.trials_done.insert(2);
        refresh(b, &mut p, &seen);
        for lang in ["de", "en", "fr"] {
            let c = builds::card_json(&bs, b, &p, 28, 2, lang);
            let a = &c["ascNow"];
            assert!(a.get("points").is_none() && a.get("key").is_none(), "{lang}: no number, no tick: {a}");
            assert_eq!(a["small"], true, "{a}");
            let want = match lang { "de" => ("Kreaturenschaden", "Vasall von K'Tash"), "fr" => ("Dégâts des Créatures", "Vassal de K'Tash"), _ => ("Minion Damage", "Vassal of K'Tash") };
            assert_eq!((a["node"].as_str(), a["toward"].as_str()), (Some(want.0), Some(want.1)), "{lang}: {a}");
        }
        // The small point allocated: now the vassal itself; then the next after the hound.
        let mut more = seen.clone();
        more.apply("AscendancyWitch1Small7", true);
        refresh(b, &mut p, &more);
        assert_eq!(builds::card_json(&bs, b, &p, 28, 2, "de")["ascNow"]["node"], "Vasall von K'Tash");
        more.apply("AscendancyWitch1Notable7", true);
        refresh(b, &mut p, &more);
        assert_eq!(builds::card_json(&bs, b, &p, 28, 2, "de")["ascNow"]["node"], "Leben", "Small4 on the way to Verändertes Fleisch");
        // Taken back (unallocated): it is the next again.
        more.apply("AscendancyWitch1Small7", false);
        refresh(b, &mut p, &more);
        assert_eq!(builds::card_json(&bs, b, &p, 28, 2, "de")["ascNow"]["node"], "Kreaturenschaden");
        let page = include_str!("page.html");
        assert!(page.contains("t.bAscNext") && !page.contains("(a.points === 1 ? t.bAscPt1 : t.bAscPts)"), "no number on the card");
        // 2.2.0n (Loyd: no trial reminder while the app cannot know the trial): points seen spent – none, even late.
        for (lvl, act) in [(28, 2), (70, 6)] {
            assert_eq!(builds::card_json(&bs, b, &p, lvl, act, "de")["asc"]["due"], false, "level {lvl}");
        }
        let mut q = p.clone();
        q.told_trials.clear();
        let note = builds::level_up_note(&bs, b, &mut q, 70, "de").unwrap_or_default();
        assert!(!note.contains("Aszendenz"), "{note}");
    }

    #[test]
    fn free_is_never_claimed_wrongly() {
        let mut s = Seen::default();
        assert!(may_be_free(None, 10), "nothing seen: as before");
        // 2.4.0: real points; the campaign's 19 free rewards (not known by their game ids) count for none.
        for id in all().builds[0].nodes.iter().filter_map(|n| node_game_id(&n.id)).take(27) {
            s.apply(&id, true);
        }
        for i in 0..19 {
            s.apply(&format!("quest_reward_unknown{i}"), true);
        }
        s.apply("AscendancyWitch1Small7", true);
        assert_eq!(main_count(&s.on), 27);
        assert!(!may_be_free(Some(&s), 28), "level 28: 27 points – all spent (Loyd: „Fertigkeitspunkte: 0“)");
        assert!(may_be_free(Some(&s), 29));
    }

    /// 2.4.0: 1.0.1 took the Stormweaver's „Shaper of Winter“ away – one who had it has a point free, not one spent.
    #[test]
    fn a_point_the_game_took_away_is_not_spent() {
        assert!(!is_point("AscendancySorceress1Notable8"));
        let on: BTreeSet<String> = ["AscendancySorceress1Notable8", "AscendancyWitch1Small7"].map(String::from).into();
        assert_eq!(asc_count(&on), 1);
        assert_eq!(main_count(&on), 0);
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
