//! 2.3.1: a build's progress survives new build data. A gem step is ticked by its place in the build's list ("g:12"), an
//! Ascendancy point too ("x:1") – when loyd.gg adds a gem or changes the order, the same place is another step. So each
//! such tick remembers what it stands for (`Progress::marks`); with new data it moves to where that step is now, and one
//! the build no longer has is laid aside (`Progress::gone`) and comes back with its step. Passive points are ticked by their number and need none of this.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::BTreeMap;

use super::builds::{Build, Progress};

/// One step of the build: its key now, what it is, and the same without the level (a section may begin elsewhere).
pub(super) struct Step {
    pub key: String,
    pub exact: String,
    loose: String,
    from: u32,
}

pub(super) fn steps(b: &Build) -> Vec<Step> {
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    let mut nth = |s: String| {
        let n = seen.entry(s.clone()).or_insert(0);
        *n += 1;
        format!("{s}#{n}")
    };
    let gems = b.gems.iter().enumerate().map(|(i, g)| {
        let loose = format!("{}|{}", g.gem.get("en").unwrap_or(""), g.support.as_ref().and_then(|s| s.get("en")).unwrap_or(""));
        (format!("g:{i}"), format!("{loose}|{}", g.from), loose, g.from)
    });
    let asc = b.asc_steps.iter().enumerate().map(|(i, a)| {
        let id = a.id.map_or_else(|| a.node.get("en").unwrap_or("").to_string(), |n| n.to_string());
        (format!("x:{i}"), id.clone(), id, 0)
    });
    gems.chain(asc).map(|(key, exact, loose, from)| Step { key, exact: nth(exact), loose, from }).collect()
}

/// The level in a mark ("Volcano|Fire Exposure|41#1" → 41).
fn level_of(mark: &str) -> u32 {
    mark.rsplit_once('#').map_or(mark, |(m, _)| m).rsplit('|').next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// A mark without its level and count.
fn loose_of(mark: &str) -> &str {
    let m = mark.rsplit_once('#').map_or(mark, |(m, _)| m);
    if m.contains('|') { m.rsplit_once('|').map_or(m, |(l, _)| l) } else { m }
}

pub(super) fn by_place(key: &str) -> bool {
    key.starts_with("g:") || key.starts_with("x:")
}

/// Where the step of each mark is among `steps`: first what is exactly the same step, then the same gem in another
/// section (the nearest level). None: the build has it no more.
pub(super) fn targets(marks: &BTreeMap<String, String>, steps: &[Step]) -> BTreeMap<String, Option<String>> {
    let mut taken: Vec<&str> = Vec::new();
    let mut to: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (key, mark) in marks {
        if let Some(s) = steps.iter().find(|s| s.exact == *mark && s.key[..2] == key[..2]) {
            to.insert(key.clone(), Some(s.key.clone()));
            taken.push(&s.key);
        }
    }
    for (key, mark) in marks {
        if to.contains_key(key) {
            continue;
        }
        let s = steps.iter().filter(|s| s.key[..2] == key[..2] && s.loose == loose_of(mark) && !taken.contains(&s.key.as_str())).min_by_key(|s| s.from.abs_diff(level_of(mark)));
        if let Some(s) = s {
            taken.push(&s.key);
        }
        to.insert(key.clone(), s.map(|s| s.key.clone()));
    }
    to
}

/// The ticks of `p` where the build's steps are now, and what each stands for remembered. True: something moved or went.
pub fn settle(b: &Build, p: &mut Progress) -> bool {
    if p.gone.is_empty() && !p.ticked.iter().chain(&p.unticked).chain(&p.log_on).chain(&p.log_off).any(|k| by_place(k)) {
        p.marks.clear();
        return false;
    }
    let steps = steps(b);
    let to = targets(&p.marks, &steps);
    // Ticked, and the build has the step no more: laid aside, never lost.
    p.gone.extend(p.marks.iter().filter(|(k, m)| p.ticked.contains(*k) && to.get(*k) == Some(&None) && !steps.iter().any(|s| s.key[..2] == k[..2] && s.loose == loose_of(m))).map(|(k, m)| format!("{}{m}", &k[..2])));
    let mut changed = false;
    let mut moved = [&p.ticked, &p.unticked, &p.log_on, &p.log_off].map(|set| {
        set.iter()
            .filter_map(|k| match to.get(k.as_str()) {
                Some(None) => {
                    changed = true;
                    None
                }
                Some(Some(new)) => {
                    changed |= new != k;
                    Some(new.to_string())
                }
                None => Some(k.clone()),
            })
            .collect::<std::collections::BTreeSet<String>>()
    });
    // Laid aside before, and the build has the step again: ticked again (not where the player says otherwise).
    let back = targets(&p.gone.iter().map(|g| (g.clone(), g[2..].to_string())).collect(), &steps);
    for (g, key) in back {
        if let Some(key) = key {
            p.gone.remove(&g);
            changed |= !moved[1].contains(&key) && moved[0].insert(key);
        }
    }
    let marks = steps.iter().filter(|s| moved.iter().any(|m| m.contains(&s.key))).map(|s| (s.key.clone(), s.exact.clone())).collect();
    p.ticked = std::mem::take(&mut moved[0]);
    p.unticked = std::mem::take(&mut moved[1]);
    p.log_on = std::mem::take(&mut moved[2]);
    p.log_off = std::mem::take(&mut moved[3]);
    p.marks = marks;
    changed
}

#[cfg(test)]
mod tests {
    use super::super::builds::{self, Builds};
    use super::super::Poe2;
    use super::*;
    use std::collections::BTreeSet;

    /// What is ticked, in words – whatever its place in the list.
    fn words(b: &Build, set: &BTreeSet<String>) -> BTreeSet<String> {
        steps(b).into_iter().filter(|s| set.contains(&s.key)).map(|s| format!("{} {}", &s.key[..1], s.loose)).collect()
    }

    /// loyd.gg's new data, made up from the built-in one: a gem more in every section, the sections' levels moved, the
    /// Ascendancy points the other way round, one gem gone.
    fn changed(slug: &str) -> (String, String) {
        let mut v: serde_json::Value = serde_json::from_str(builds::BUILT_IN).unwrap();
        let b = v["builds"].as_array_mut().unwrap().iter_mut().find(|b| b["slug"] == slug).unwrap();
        let way = b["aszendenzWeg"].as_array_mut().unwrap();
        way.reverse();
        way.iter_mut().enumerate().for_each(|(i, a)| a["pruefung"] = (i as u32 + 1).min(4).into());
        let mut gone = String::new();
        for (i, s) in b["gemmen"].as_array_mut().unwrap().iter_mut().enumerate() {
            let g = s["gruppen"].as_array_mut().unwrap();
            if i == 0 {
                gone = g.remove(g.len() - 1)["gemme"]["en"].as_str().unwrap().to_string();
            }
            g.insert(0, serde_json::json!({ "gemme": { "de": "Klinge", "en": "Jagged Edge" }, "unterstuetzungen": [] }));
        }
        (v.to_string(), gone)
    }

    #[test]
    fn a_build_played_halfway_keeps_its_progress() {
        let slug = "minion-army-infernalist";
        let mut p = Poe2::for_test();
        p.builds = Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.run.character = Some("Me".into());
        p.run.level = 30;
        p.build_do("pick", slug);
        let old = p.builds.get(slug).unwrap().clone();
        // Halfway: some gems ahead ticked, one taken back, an Ascendancy point, passive points.
        let n = old.gems.len();
        for k in [format!("g:{}", n / 2), format!("g:{}", n - 1), "x:1".to_string(), format!("n:{}", old.nodes[40].id)] {
            p.build_do("tick", &k);
        }
        let before = p.picks["Me"].builds[slug].clone();
        assert!(before.marks.len() >= 3, "{before:?}");
        assert_eq!(old.asc_steps[1].node.get("en").map(str::is_empty), Some(false));
        let (text, gone) = changed(slug);
        p.settle_picks();
        p.builds = Builds::parse(&text, &p.build_fields).unwrap();
        p.migrate_picks(1);
        let new = p.builds.get(slug).unwrap().clone();
        let after = p.picks["Me"].builds[slug].clone();
        assert_ne!(new.asc_steps[1].id, old.asc_steps[1].id, "the data really changed");
        assert_ne!(before.ticked, after.ticked, "other places …");
        let not_gone = |w: BTreeSet<String>| w.into_iter().filter(|w| !w.starts_with(&format!("g {gone}|"))).collect::<BTreeSet<_>>();
        assert_eq!(not_gone(words(&old, &before.ticked)), words(&new, &after.ticked), "… the same steps");
        assert_eq!(not_gone(words(&old, &before.unticked)), words(&new, &after.unticked));
        assert!(after.ticked.contains(&format!("n:{}", old.nodes[40].id)));
        assert_eq!((before.trials_done, before.told_sections), (after.trials_done.clone(), after.told_sections.clone()));
        // Kept in the file, and once more changes nothing.
        let again: Progress = serde_json::from_str(&serde_json::to_string(&after).unwrap()).unwrap();
        assert_eq!(again, after);
        assert!(!p.settle_picks());
        // And back to the old data (loyd.gg takes it back): where it was.
        p.builds = Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.migrate_picks(2);
        assert_eq!(words(&old, &before.ticked), words(&old, &p.picks["Me"].builds[slug].ticked), "also the one laid aside");
        assert!(p.picks["Me"].builds[slug].gone.is_empty());
    }

    /// 2.4.0: Knight and Infiltrator from 10 planned Ascendancy points to 8 – the ticks go with their points, a point no longer
    /// planned is laid aside, never another one ticked in its place.
    #[test]
    fn the_two_previews_with_eight_points_keep_their_ticks() {
        let f = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        let bs = Builds::parse(builds::BUILT_IN, &f).unwrap();
        // As 2.3.1 kept them: every point ticked, in the old order.
        for (slug, old, stay) in [
            ("duelist-knight-1-0", vec!["52006#1", "36189#1", "39210#1", "7040#1", "52121#1"], vec!["52006#1", "36189#1", "7040#1", "52121#1"]),
            ("shadow-infiltrator-1-0", vec!["58418#1", "38263#1", "1226#1", "42151#1"], vec!["58418#1", "38263#1", "42151#1"]),
        ] {
            let b = bs.get(slug).unwrap();
            for n in 0..=old.len() {
                let mut p = Progress { ticked: (0..n).map(|i| format!("x:{i}")).collect(), marks: (0..n).map(|i| (format!("x:{i}"), old[i].to_string())).collect(), ..Default::default() };
                settle(b, &mut p);
                let on: Vec<String> = steps(b).into_iter().filter(|s| p.ticked.contains(&s.key)).map(|s| s.exact).collect();
                let want: Vec<&str> = old[..n].iter().copied().filter(|o| stay.contains(o)).collect();
                assert_eq!(on, want, "{slug} with {n} ticked");
                assert_eq!(p.gone.len(), n - want.len(), "{slug}: laid aside, not lost");
            }
        }
    }

    /// A pick of 2.3.0 (no marks): what it stands for is taken from the data in use at the first start.
    #[test]
    fn a_pick_from_2_3_0_is_marked_at_the_start() {
        let bs = Builds::parse(builds::BUILT_IN, &serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap()).unwrap();
        let b = bs.get("boneshatter-titan").unwrap();
        let mut p: Progress = serde_json::from_str(r#"{"ticked":["g:3","n:1","x:2"],"unticked":["g:1"]}"#).unwrap();
        assert!(!settle(b, &mut p), "nothing moves");
        assert_eq!(p.marks.keys().cloned().collect::<Vec<_>>(), ["g:1", "g:3", "x:2"]);
        let mut empty = Progress { ticked: BTreeSet::from(["n:1".to_string()]), ..Default::default() };
        assert!(!settle(b, &mut empty) && empty.marks.is_empty());
    }

    /// What a builds.json says, for comparing outside: every step as a tick knows it, the way's points and the game file's.
    /// `LOYD_DUMP_IN`: files by "|"; each gets a ".steps.json" beside it.
    #[test]
    #[ignore]
    fn dump_the_steps() {
        let Ok(files) = std::env::var("LOYD_DUMP_IN") else { return };
        let f = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        for path in files.split('|') {
            let bs = Builds::parse(&std::fs::read_to_string(path).unwrap(), &f).unwrap();
            let out: serde_json::Map<String, serde_json::Value> = bs
                .builds
                .iter()
                .map(|b| {
                    let of = |k: &str| steps(b).into_iter().filter(|s| s.key.starts_with(k)).map(|s| s.exact).collect::<Vec<_>>();
                    let way: Vec<&str> = b.nodes.iter().map(|n| n.id.as_str()).collect();
                    (b.slug.clone(), serde_json::json!({ "g": of("g:"), "x": of("x:"), "way": way, "file": super::super::buildfile::build_json(b, "de") }))
                })
                .collect();
            std::fs::write(format!("{path}.steps.json"), serde_json::to_string(&out).unwrap()).unwrap();
        }
    }

    /// loyd.gg's next data against the built-in one (a copy given by path): every build, every tick.
    #[test]
    #[ignore]
    fn the_next_data_of_loyd_gg() {
        let Ok(path) = std::env::var("LOYD_LIVE_BUILDS") else { return };
        let f = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        let (old, new) = (Builds::parse(builds::BUILT_IN, &f).unwrap(), Builds::parse(&std::fs::read_to_string(path).unwrap(), &f).unwrap());
        for b in &old.builds {
            let n = new.get(&b.slug).unwrap_or_else(|| panic!("{} gone", b.slug));
            let mut p = Progress { ticked: steps(b).into_iter().map(|s| s.key).collect(), ..Default::default() };
            settle(b, &mut p);
            let was = words(b, &p.ticked);
            settle(n, &mut p);
            let now = words(n, &p.ticked);
            let all: BTreeSet<String> = steps(n).into_iter().map(|s| format!("{} {}", &s.key[..1], s.loose)).collect();
            assert!(now.is_subset(&was), "{}: ticked but never done: {:?}", b.slug, now.difference(&was));
            assert_eq!(now, was.intersection(&all).cloned().collect(), "{}", b.slug);
            println!("{}: {} of {} steps stay, {} new", b.slug, now.len(), was.len(), all.len() - now.len());
        }
    }
}
