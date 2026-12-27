//! 2.4.0, once: the passive tree of 1.0.1 changed the way of two builds („Geladener Schlag · Ritter“ 69 → 72 points,
//! „Arc · Sturmweberin“ 94 → 93). A point ticked or seen in the log is known by its number and stays by itself. But a
//! point done only by the level is counted along the way – and there the places moved: three new points would be done
//! although nobody took them, three taken ones open again. So what the level had given on the old way stays given
//! (`Progress::ticked`), and what is new to it stays open until it is taken (`Progress::fresh`). Only where the old way
//! can still be walked in the game (the Stormweaver's: one point longer) and is already behind, its new shortcut is no
//! longer needed: done. (The Knight's cannot – a link is gone, the three new points are really missing.)
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::BTreeMap;

use super::builds::{Build, Builds, Picks, Progress};

pub const DONE_KEY: &str = "loyd.poe2.way101";

/// The ways until 2.3.1, where 1.0.1 made another one: build → its points in their order (the first is point 1).
fn old_ways() -> BTreeMap<String, Vec<String>> {
    serde_json::from_str(include_str!("../../../../src/data/poe2/wege-1-0-0.json")).expect("the old ways")
}

/// One build's progress carried over at the character's level. True: something was kept or left open.
pub fn carry(old: &[String], b: &Build, p: &mut Progress, level: u32) -> bool {
    let before = |id: &str| old.iter().position(|o| o == id).is_some_and(|i| i as u32 + 2 < level);
    let was = |id: &String| {
        let k = format!("n:{id}");
        p.ticked.contains(&k) || (!p.unticked.contains(&k) && (p.log_on.contains(&k) || (!p.log_off.contains(&k) && before(id))))
    };
    let mut left = old.iter().filter(|o| b.nodes.iter().all(|n| n.id != **o)).peekable();
    let walkable = super::baum::get().loose(&b.cls, &old.iter().filter_map(|o| o.parse().ok()).collect::<Vec<_>>()).is_empty();
    let behind = walkable && left.peek().is_some() && left.all(was);
    let mut changed = false;
    for n in &b.nodes {
        let key = format!("n:{}", n.id);
        // Said by hand or by the log: known by its number, nothing to carry.
        if [&p.ticked, &p.unticked, &p.log_on, &p.log_off].iter().any(|s| s.contains(&key)) {
            continue;
        }
        let had = before(&n.id) || (behind && !old.contains(&n.id));
        changed |= match (had, n.point + 1 < level) {
            (true, false) => p.ticked.insert(key),
            (false, true) => p.fresh.insert(key),
            _ => false,
        };
    }
    changed
}

/// Every character's: `level_of` its level (0: not known – nothing was done by the level).
pub fn carry_all(picks: &mut Picks, builds: &Builds, level_of: impl Fn(&str) -> u32) -> usize {
    let mut n = 0;
    for (slug, old) in old_ways() {
        let Some(b) = builds.get(&slug) else { continue };
        for (who, pick) in picks.iter_mut() {
            if let Some(p) = pick.builds.get_mut(&slug) {
                n += usize::from(carry(&old, b, p, level_of(who)));
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::super::{Poe2, builds, run};
    use super::*;
    use std::collections::BTreeSet;

    const KNIGHT: &str = "charged-slash-knight";
    const STORM: &str = "arc-stormweaver";

    fn list() -> Builds {
        Builds::parse(builds::BUILT_IN, &serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap()).unwrap()
    }

    fn done(b: &Build, p: &Progress, level: u32) -> BTreeSet<String> {
        b.nodes.iter().filter(|n| b.done(p, &format!("n:{}", n.id), level)).map(|n| n.id.clone()).collect()
    }

    #[test]
    fn exactly_these_two_ways_are_others_and_nothing_slips_at_any_level() {
        let bs = list();
        let ways = old_ways();
        assert_eq!(ways.keys().map(String::as_str).collect::<Vec<_>>(), [STORM, KNIGHT]);
        for (slug, new, len) in [(KNIGHT, vec!["29997", "30636", "57292"], 72), (STORM, vec!["13511"], 93)] {
            let (b, old) = (bs.get(slug).unwrap(), &ways[slug]);
            // Counted along the way, one by one: the old list's places are its point numbers.
            assert!(b.nodes.iter().enumerate().all(|(i, n)| n.point as usize == i + 1), "{slug}");
            assert_eq!(b.nodes.len(), len, "{slug}");
            assert_eq!(b.nodes.iter().map(|n| n.id.as_str()).filter(|i| !old.iter().any(|o| o == i)).collect::<Vec<_>>(), new, "{slug}");
            for level in 0..=100u32 {
                let mut p = Progress::default();
                carry(old, b, &mut p, level);
                // Exactly what the old way had done, as far as the new one goes there – and the Stormweaver's shortcut,
                // once her old way (points 50 and 51) is behind.
                let mut was: BTreeSet<String> = old.iter().enumerate().filter(|(i, _)| *i as u32 + 2 < level).map(|(_, o)| o.clone()).filter(|o| b.nodes.iter().any(|n| n.id == *o)).collect();
                if slug == STORM && level > 52 {
                    was.insert("13511".into());
                    let next = old.get(level as usize - 2).or(old.last()).unwrap();
                    assert!(level > 95 || b.next_nodes(&p, level)[0].id == *next, "L{level}: the next point stays the same");
                }
                assert_eq!(done(b, &p, level), was, "{slug} L{level}");
                // Later levels take nothing back, and a new point stays open until it is ticked – then it is done.
                assert!(was.is_subset(&done(b, &p, 100)), "{slug} L{level}");
                if let Some(id) = new.iter().find(|i| p.fresh.contains(&format!("n:{i}"))) {
                    let key = format!("n:{id}");
                    assert_eq!(b.next_nodes(&p, level)[0].id, *id, "{slug} L{level}: the new point is the next one");
                    assert!(!b.done(&p, &key, 100));
                    builds::toggle(b, &mut p, &key, level);
                    assert!(b.done(&p, &key, level));
                    builds::toggle(b, &mut p, &key, level);
                    assert!(!b.done(&p, &key, level), "and taken back again");
                    p.log_on.insert(key.clone());
                    assert!(b.done(&p, &key, level), "the log knows better");
                }
            }
        }
    }

    #[test]
    fn ticks_and_what_the_log_saw_stay_as_they_are() {
        let bs = list();
        for (slug, old) in old_ways() {
            let b = bs.get(&slug).unwrap();
            // Every second point by hand, one taken back by hand, two by the log.
            let key = |i: usize| format!("n:{}", old[i]);
            let mut p = Progress { ticked: (0..old.len()).step_by(2).map(key).collect(), unticked: [key(5)].into(), log_on: [key(7)].into(), log_off: [key(9)].into(), ..Default::default() };
            let was = p.clone();
            carry(&old, b, &mut p, 80);
            // Ahead by hand on the Stormweaver's old way: the shortcut is behind her too.
            if slug == STORM {
                let mut q = Progress { ticked: old.iter().take(60).map(|o| format!("n:{o}")).collect(), ..Default::default() };
                carry(&old, b, &mut q, 20);
                assert_eq!(b.next_nodes(&q, 20)[0].id, old[60]);
            }
            assert!(p.ticked.is_superset(&was.ticked), "{slug}: also those the way has no more");
            assert_eq!((&p.unticked, &p.log_on, &p.log_off), (&was.unticked, &was.log_on, &was.log_off), "{slug}");
            assert!(!b.done(&p, &key(5), 80) && b.done(&p, &key(7), 80) && !b.done(&p, &key(9), 80), "{slug}");
        }
    }

    #[test]
    fn every_character_by_its_own_level_and_only_once() {
        let mut p = Poe2::for_test();
        p.builds = list();
        let pick = |slug: &str| builds::Pick { slug: Some(slug.into()), builds: [(slug.to_string(), Progress::default())].into(), ..Default::default() };
        p.run = run::Run { character: Some("Ritter".into()), level: 70, ..Default::default() };
        p.x.others.insert("Sturm".into(), run::Run { character: Some("Sturm".into()), level: 60, ..Default::default() });
        p.picks = [("Ritter".to_string(), pick(KNIGHT)), ("Sturm".to_string(), pick(STORM)), ("Klein".to_string(), pick(KNIGHT)), ("Andere".to_string(), pick("minion-army-infernalist"))].into();
        assert_eq!(p.carry_ways(), 2);
        assert_eq!(p.picks["Ritter"].builds[KNIGHT].fresh, ["n:29997", "n:30636", "n:57292"].map(String::from).into());
        assert!(p.picks["Sturm"].builds[STORM].fresh.len() == 1 && !p.picks["Sturm"].builds[STORM].fresh.contains("n:13511"), "only the point that was next");
        assert_eq!(p.picks["Klein"].builds[KNIGHT], Progress::default(), "level not known: nothing touched");
        assert_eq!(p.picks["Andere"].builds["minion-army-infernalist"], Progress::default());
        // Kept in the file, and read back the same.
        let text = serde_json::to_string(&p.picks).unwrap();
        assert_eq!(builds::read_picks(&text), p.picks);
        // At the start, once, after the ticks of 2.3.0 are read and before anything is written with the new way.
        let src = include_str!("mod.rs");
        assert!(src.contains("state.lock().rescue_picks();\n    state.lock().carry_ways_once();\n    state.lock().migrate_picks("));
    }
}
