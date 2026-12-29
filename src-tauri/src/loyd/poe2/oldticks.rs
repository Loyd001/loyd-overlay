//! 2.3.1, once: the ticks 2.3.0 kept. It knew a gem step or an Ascendancy point only by its place in the build's list
//! ("g:12"), and loyd.gg changed the lists of 26 builds on 26.12.2026 at 04:22 – while 2.3.0 was still in use. So before
//! anything else reads them, each such tick gets the step it was made for: the old list's (kept here,
//! `schritte-2512.json`), or the new one's when it was surely made after the change. What tells them apart: when the
//! ticks were last written, when the new list came (both files' times), and the app's own safety copies
//! (Dokumente\loyd.gg\Sicherung). Not to be told apart: the old list, and one short hint. keep.rs then moves them.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;

use super::builds::{self, Builds, Picks, Progress};
use super::keep;

/// "hint": done, the hint still waits; "done": all said. Never a second time.
pub const DONE_KEY: &str = "loyd.poe2.picks231";
/// The picks file as 2.3.0 left it.
pub const COPY: &str = "poe2-build-vor-2.3.1.json";
/// loyd.gg's new lists went live: 26.12.2026, 04:22 (German time).
pub const NEW_FROM: i64 = 1_798_255_320_000;
/// A copy at the start is made about 30 s after the list was fetched: what it has ticked is from before.
const START_COPY_MS: i64 = 60_000;
pub const HINT_MS: i64 = 12_000;

pub fn hint(lang: &str) -> &'static str {
    match lang {
        "en" => "🔄 Your builds were updated – take a quick look at your ticks.",
        "fr" => "🔄 Tes builds ont été mis à jour – jette un œil à tes coches.",
        _ => "🔄 Deine Builds wurden aktualisiert – schau kurz über deine Haken.",
    }
}

/// The steps of a build by their place, as keep.rs marks them.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Places {
    g: Vec<String>,
    x: Vec<String>,
}

impl Places {
    fn of(b: &builds::Build) -> Self {
        let of = |k: &str| keep::steps(b).into_iter().filter(|s| s.key.starts_with(k)).map(|s| s.exact).collect();
        Self { g: of("g:"), x: of("x:") }
    }

    fn at(&self, key: &str) -> Option<&String> {
        let (kind, i) = key.split_once(':')?;
        (if kind == "g" { &self.g } else { &self.x }).get(i.parse::<usize>().ok()?)
    }
}

#[derive(Deserialize)]
struct Old {
    builds: BTreeMap<String, Places>,
    /// Where the list built into 2.3.0 was another one (used only by who never was online with it).
    #[serde(rename = "ohneNetz")]
    offline: BTreeMap<String, Places>,
}

fn old() -> Old {
    serde_json::from_str(include_str!("../../../../src/data/poe2/schritte-2512.json")).expect("the old lists")
}

/// What is known about when the ticks were made.
#[derive(Default)]
pub struct Known {
    /// The list 2.3.0 used last (None: it never fetched one, only its own), and since when.
    pub list: Option<Builds>,
    pub list_at: i64,
    /// The ticks were last written.
    pub picks_at: i64,
    /// The ticks in the safety copies, the oldest first.
    pub copies: Vec<(i64, Picks)>,
}

fn written(path: &Path) -> i64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(i64::MAX, |d| d.as_millis() as i64)
}

impl Known {
    pub fn read(dir: &Path, copies: Option<&Path>, f: &builds::Fields) -> Self {
        let kept = dir.join(builds::KEPT);
        let copies = copies.map(|r| crate::loyd::backup::file_over_time(r, builds::FILE)).unwrap_or_default();
        Self {
            list: std::fs::read_to_string(&kept).ok().and_then(|t| Builds::parse(&t, f)),
            list_at: written(&kept),
            picks_at: written(&dir.join(builds::FILE)),
            copies: copies.into_iter().map(|(at, t)| (at, t.map(|t| builds::read_picks(&t)).unwrap_or_default())).collect(),
        }
    }
}

/// The picks file laid beside, as it is – once, never written over.
pub fn keep_a_copy(dir: &Path) {
    let (from, to) = (dir.join(builds::FILE), dir.join(COPY));
    if from.exists() && !to.exists() {
        if let Err(e) = std::fs::copy(&from, &to) {
            crate::loyd::diag::line(&format!("poe2 builds: no copy of the old ticks: {e}"));
        }
    }
}

/// For the log: ticks read, by the old list and by the new one, and those of builds in use nothing tells the list of.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    pub ticks: usize,
    pub old: usize,
    pub new: usize,
    pub unsure: usize,
}

type Set = fn(&Progress) -> &BTreeSet<String>;
const SETS: [Set; 4] = [|p| &p.ticked, |p| &p.unticked, |p| &p.log_on, |p| &p.log_off];

/// Every tick by place without a mark gets one (`Progress::marks`); keep.rs moves it from there.
pub fn rescue(picks: &mut Picks, known: &Known) -> Found {
    let old = old();
    let mut found = Found::default();
    // The last copy from before the change, and the first one after it (the very first, or the oldest one still kept).
    let before = known.copies.iter().rev().find(|c| c.0 < NEW_FROM).map(|c| &c.1);
    let after = known.copies.iter().find(|c| c.0 >= NEW_FROM);
    let first = before.is_some() || known.copies.len() < crate::loyd::backup::KEEP;
    for (who, pick) in picks.iter_mut() {
        let used = pick.slug.clone();
        for (slug, p) in pick.builds.iter_mut() {
            let was = known.list.is_none().then(|| old.offline.get(slug)).flatten().or_else(|| old.builds.get(slug));
            // (The previews are the app's own list, never loyd.gg's: 2.3.0 had only the old one. 2.4.0 changed two of them.)
            let now = known.list.as_ref().and_then(|l| l.get(slug)).filter(|b| b.v10 != "vorschau");
            let list = now.map(Places::of);
            let in_copy = |c: Option<&Picks>, set: Set, k: &str| c.and_then(|c| c.get(who)).and_then(|c| c.builds.get(slug)).is_some_and(|c| set(c).contains(k));
            let mut by_new: BTreeSet<String> = BTreeSet::new();
            let mut marks: BTreeMap<String, String> = BTreeMap::new();
            for set in SETS {
                for k in set(p).iter().filter(|k| keep::by_place(k) && !p.marks.contains_key(*k)) {
                    if marks.contains_key(k) {
                        continue;
                    }
                    let (o, n) = (was.and_then(|w| w.at(k)), list.as_ref().and_then(|l| l.at(k)));
                    // (By the new list, sure.)
                    let (new, sure) = match after {
                        _ if o.is_none() || n.is_none() => (o.is_none(), true),
                        _ if known.picks_at < NEW_FROM || in_copy(before, set, k) => (false, true),
                        Some((at, c)) if in_copy(Some(c), set, k) => (false, first && known.list_at <= at + START_COPY_MS),
                        Some((at, _)) => (true, known.list_at <= at + START_COPY_MS),
                        None => (false, false),
                    };
                    let Some(mark) = (if new { n } else { o }) else { continue };
                    found.ticks += 1;
                    if o != n && n.is_some() {
                        *(if new { &mut found.new } else { &mut found.old }) += 1;
                        found.unsure += (!sure && used.as_deref() == Some(slug.as_str())) as usize;
                    }
                    if new {
                        by_new.insert(k.clone());
                    }
                    marks.insert(k.clone(), mark.clone());
                }
            }
            // Put right by hand with the new list: that word is the last one.
            if let Some(b) = now {
                let taken_back = after.filter(|c| known.list_at <= c.0 + START_COPY_MS).and_then(|c| c.1.get(who)).and_then(|c| c.builds.get(slug));
                let undone: BTreeSet<&String> = p.unticked.iter().filter(|k| by_new.contains(*k)).chain(taken_back.into_iter().flat_map(|c| c.ticked.iter()).filter(|k| keep::by_place(k) && !p.ticked.contains(*k))).collect();
                let done: BTreeSet<&String> = p.ticked.iter().filter(|k| by_new.contains(*k)).collect();
                let of_old = marks.iter().filter(|(k, _)| !by_new.contains(*k)).map(|(k, m)| (k.clone(), m.clone())).collect();
                let to = keep::targets(&of_old, &keep::steps(b));
                let hits = |set: &BTreeSet<String>, new: &BTreeSet<&String>| -> Vec<String> { set.iter().filter(|k| to.get(*k).and_then(Option::as_ref).is_some_and(|t| new.contains(t))).cloned().collect() };
                let (a, b) = (hits(&p.ticked, &undone), hits(&p.unticked, &done));
                a.iter().for_each(|k| drop(p.ticked.remove(k)));
                b.iter().for_each(|k| drop(p.unticked.remove(k)));
            }
            p.marks.extend(marks);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::Poe2;
    use super::*;

    const HOUR: i64 = 3_600_000;

    fn fields() -> builds::Fields {
        serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap()
    }

    fn new_list() -> Builds {
        Builds::parse(builds::BUILT_IN, &fields()).unwrap()
    }

    /// A pick as 2.3.0 wrote it: no marks.
    fn pick(slug: &str, ticked: &[String]) -> builds::Pick {
        let p = Progress { ticked: ticked.iter().cloned().collect(), ..Default::default() };
        builds::Pick { slug: Some(slug.into()), builds: BTreeMap::from([(slug.to_string(), p)]), ..Default::default() }
    }

    fn picks(of: &[(&str, &str, &[String])]) -> Picks {
        of.iter().map(|(who, slug, t)| (who.to_string(), pick(slug, t))).collect()
    }

    /// Without the count: the same step may be the build's first or second of its kind.
    fn plain(mark: &str) -> String {
        mark.rsplit_once('#').map_or(mark, |m| m.0).to_string()
    }

    /// The ticks after everything, as marks; what was laid aside too.
    fn after(p: &mut Poe2, who: &str, slug: &str) -> (BTreeSet<String>, BTreeSet<String>) {
        p.migrate_picks(1);
        let b = p.builds.get(slug).unwrap().clone();
        let at = Places::of(&b);
        let pr = &p.picks[who].builds[slug];
        (pr.ticked.iter().filter(|k| keep::by_place(k)).map(|k| at.at(k).unwrap().clone()).collect(), pr.gone.clone())
    }

    fn poe2(picks: Picks) -> Poe2 {
        let mut p = Poe2::for_test();
        p.builds = new_list();
        p.picks = picks;
        p
    }

    /// A place where the lists differ and the old step is still in the build (the `n`th).
    fn differs(slug: &str, n: usize) -> usize {
        let (was, now) = (&old().builds[slug], Places::of(new_list().get(slug).unwrap()));
        let gem = |m: &str| m.rsplit_once('|').unwrap().0.to_string();
        (0..was.g.len()).filter(|i| now.g[*i] != was.g[*i] && now.g.iter().any(|m| gem(m) == gem(&was.g[*i]))).nth(n).expect("such a step")
    }

    /// Every build, every step ticked by the old list: whichever list 2.3.0 had last, each is where it was meant, and
    /// what the build no longer has is laid aside – none is lost, none is made up.
    #[test]
    fn all_builds_all_ticks_by_the_old_list() {
        let (old, new) = (old(), new_list());
        assert_eq!(old.builds.len(), new.builds.len());
        // One character for every tick, all at once.
        let mut all = Picks::new();
        let mut ticks: Vec<(String, &str, String, &String)> = Vec::new();
        for b in &new.builds {
            let was = &old.builds[&b.slug];
            for (k, mark) in was.g.iter().enumerate().map(|(i, m)| (format!("g:{i}"), m)).chain(was.x.iter().enumerate().map(|(i, m)| (format!("x:{i}"), m))) {
                let who = format!("{} {k}", b.slug);
                all.insert(who.clone(), pick(&b.slug, std::slice::from_ref(&k)));
                ticks.push((who, &b.slug, k, mark));
            }
        }
        let known = Known { list: Some(new.clone()), list_at: NEW_FROM + HOUR, picks_at: NEW_FROM - HOUR, copies: vec![] };
        let mut p = poe2(all);
        assert!(p.rescue_picks_with(&known), "some steps are gone: the hint");
        p.migrate_picks(1);
        let now: BTreeMap<&str, Places> = new.builds.iter().map(|b| (b.slug.as_str(), Places::of(b))).collect();
        let (mut moved, mut aside) = (0, 0);
        for (who, slug, k, mark) in ticks {
            let (pr, now) = (&p.picks[&who].builds[slug], &now[slug]);
            assert_eq!(pr.ticked.len() + pr.gone.len(), 1, "{who} {mark}: {pr:?}");
            let step = |m: &str| if k.starts_with("g:") { plain(m).rsplit_once('|').unwrap().0.to_string() } else { plain(m) };
            match pr.ticked.first() {
                Some(t) => {
                    assert_eq!(step(now.at(t).unwrap()), step(mark), "{who}");
                    moved += (*t != k) as usize;
                }
                None => {
                    assert_eq!(pr.gone.first().unwrap()[2..], **mark);
                    assert!(!(if k.starts_with("g:") { &now.g } else { &now.x }).iter().any(|m| step(m) == step(mark)), "{who} {mark}");
                    aside += 1;
                }
            }
        }
        println!("{moved} moved, {aside} laid aside");
        assert!(moved > 250 && aside > 20 && aside < 80, "{moved} moved, {aside} laid aside");
    }

    /// The whole old list ticked at once stays whole.
    #[test]
    fn everything_ticked_stays_ticked() {
        let (old, new) = (old(), new_list());
        let places = |was: &Places| -> Vec<String> { (0..was.g.len()).map(|i| format!("g:{i}")).chain((0..was.x.len()).map(|i| format!("x:{i}"))).collect() };
        let mut p = poe2(new.builds.iter().map(|b| (b.slug.clone(), pick(&b.slug, &places(&old.builds[&b.slug])))).collect());
        p.rescue_picks_with(&Known { list: Some(new.clone()), list_at: NEW_FROM + HOUR, picks_at: NEW_FROM - HOUR, copies: vec![] });
        for b in &new.builds {
            let was = &old.builds[&b.slug];
            let (got, gone) = after(&mut p, &b.slug, &b.slug);
            let loose = |m: &String| plain(m).rsplit_once('|').map_or(plain(m), |l| l.0.to_string());
            let want: BTreeSet<String> = was.g.iter().chain(&was.x).map(loose).collect();
            let have: BTreeSet<String> = got.iter().map(loose).chain(gone.iter().map(|g| loose(&g[2..].to_string()))).collect();
            assert_eq!(have, want, "{}", b.slug);
        }
    }

    /// 2.4.0: the previews are the app's own – ticked in 2.3.0 long after loyd.gg's change, still by the old list. Nobody gets
    /// a point ticked that is new in 2.4.0 (the Infiltrator's third trial).
    #[test]
    fn the_previews_always_by_the_old_list() {
        let new = new_list();
        for (slug, want, aside) in [("duelist-knight-1-0", vec!["52006#1", "36189#1"], "x:39210#1"), ("shadow-infiltrator-1-0", vec!["58418#1", "38263#1"], "x:1226#1")] {
            let ticks: Vec<String> = (0..3).map(|i| format!("x:{i}")).collect();
            let copies = vec![(NEW_FROM + HOUR, picks(&[("Me", slug, &ticks[..1])]))];
            let mut p = poe2(picks(&[("Me", slug, &ticks)]));
            p.rescue_picks_with(&Known { list: Some(new.clone()), list_at: NEW_FROM + HOUR, picks_at: NEW_FROM + 9 * HOUR, copies });
            let (got, gone) = after(&mut p, "Me", slug);
            assert_eq!((got, gone), (want.into_iter().map(String::from).collect(), [aside.to_string()].into()), "{slug}");
        }
    }

    /// 2.3.0 with the old builds, or never online: the old list, sure – no hint for what is still there.
    #[test]
    fn with_the_old_builds_or_without_internet() {
        let slug = "blade-of-night-assassin";
        let (old, new) = (old(), new_list());
        let k = differs(slug, 0);
        let mark = &old.builds[slug].g[k];
        assert_ne!(Places::of(new.get(slug).unwrap()).g[k], *mark, "the lists differ there");
        // (Never online: no list kept; the ticks were written long after the change – still the old list's.)
        let known = Known { list: None, list_at: i64::MAX, picks_at: NEW_FROM + 90 * HOUR, copies: vec![] };
        let mut p = poe2(picks(&[("Me", slug, &[format!("g:{k}")])]));
        assert!(!p.rescue_picks_with(&known));
        let (got, gone) = after(&mut p, "Me", slug);
        assert!(gone.is_empty() && got.len() == 1 && got.first().unwrap().starts_with(plain(mark).rsplit_once('|').unwrap().0), "{got:?}");
        // The list built into 2.3.0 was another one in four builds.
        let off = &old.offline["arc-stormweaver"].g;
        let i = off.iter().position(|m| m.starts_with("Lightning Bolt||")).unwrap();
        let mut p = poe2(picks(&[("Me", "arc-stormweaver", &[format!("g:{}", i + 4)])]));
        p.rescue_picks_with(&known);
        let (got, _) = after(&mut p, "Me", "arc-stormweaver");
        assert_eq!(plain(got.first().unwrap()), plain(&off[i + 4]));
    }

    /// Several characters with several builds, some ticked before the change and some after it: told apart by the copies.
    #[test]
    fn before_and_after_the_change_told_apart() {
        let (a, b) = ("blade-of-night-assassin", "trap-infiltrator");
        let (old, new) = (old(), new_list());
        let key = |i: usize| format!("g:{i}");
        let (ka, kb) = (differs(a, 0), differs(b, 0));
        let start = NEW_FROM + 10 * HOUR;
        let list = Some(new.clone());
        // The copy at the first start after the change: Eins had one, Zwei another. After it: Eins ticked 20, Drei began.
        let copies = vec![(NEW_FROM - 9 * HOUR, picks(&[("Eins", a, &[key(ka)])])), (start + 30_000, picks(&[("Eins", a, &[key(ka)]), ("Zwei", b, &[key(kb)])]))];
        let now = picks(&[("Eins", a, &[key(ka), key(20)]), ("Zwei", b, &[key(kb)]), ("Drei", b, &[key(kb)])]);
        let known = Known { list, list_at: start + 2_000, picks_at: start + HOUR, copies };
        let mut p = poe2(now.clone());
        assert!(!p.rescue_picks_with(&known), "all sure: no hint");
        let (na, nb) = (Places::of(new.get(a).unwrap()), Places::of(new.get(b).unwrap()));
        let loose = |m: &str| plain(m).rsplit_once('|').unwrap().0.to_string();
        let (got, _) = after(&mut p, "Eins", a);
        assert_eq!(got.iter().map(|m| loose(m)).collect::<BTreeSet<_>>(), BTreeSet::from([loose(&old.builds[a].g[ka]), loose(&na.g[20])]));
        let (got, _) = after(&mut p, "Zwei", b);
        assert_eq!(loose(got.first().unwrap()), loose(&old.builds[b].g[kb]));
        let (got, _) = after(&mut p, "Drei", b);
        assert_eq!(got.first(), Some(&nb.g[kb]), "ticked by the new list: stays there");
        // Without any copy it cannot be told: the old list, and the hint.
        let mut p = poe2(now);
        assert!(p.rescue_picks_with(&Known { copies: vec![], ..known }));
        let (got, _) = after(&mut p, "Zwei", b);
        assert_eq!(loose(got.first().unwrap()), loose(&old.builds[b].g[kb]));
    }

    /// A step 2.3.0 showed as done by mistake and the player took back: stays taken back.
    #[test]
    fn what_was_put_right_by_hand_stays() {
        let slug = "blade-of-night-assassin";
        let (old, new) = (old(), new_list());
        let now = Places::of(new.get(slug).unwrap());
        // Two old ticks; one's step is, in the new list, at the place of the other.
        let loose = |m: &str| plain(m).rsplit_once('|').unwrap().0.to_string();
        let was = &old.builds[slug].g;
        let (i, j) = (0..was.len()).flat_map(|i| (0..was.len()).map(move |j| (i, j))).find(|(i, j)| i != j && now.g[*j] == was[*i]).or_else(|| (0..was.len()).flat_map(|i| (0..was.len()).map(move |j| (i, j))).find(|(i, j)| i != j && loose(&now.g[*j]) == loose(&was[*i]))).expect("a moved step");
        let (i, j) = (format!("g:{i}"), format!("g:{j}"));
        let start = NEW_FROM + 10 * HOUR;
        let copies = vec![(start + 30_000, picks(&[("Me", slug, &[i.clone(), j.clone()])]))];
        let known = Known { list: Some(new.clone()), list_at: start, picks_at: start + HOUR, copies };
        let mut p = poe2(picks(&[("Me", slug, std::slice::from_ref(&i))]));
        p.rescue_picks_with(&known);
        let (got, gone) = after(&mut p, "Me", slug);
        assert!(got.is_empty() && gone.is_empty(), "taken back with the new list in front: {got:?}");
    }

    /// The next start does not move anything again; the file as it was lies beside, never written over.
    #[test]
    fn once_and_with_a_copy() {
        let slug = "blade-of-night-assassin";
        let dir = std::env::temp_dir().join(format!("loyd-oldticks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = poe2(picks(&[("Me", slug, &["g:5".to_string(), "x:1".to_string(), "n:77".to_string()])]));
        p.dir = dir.clone();
        let was = serde_json::to_string(&p.picks).unwrap();
        assert!(!was.contains("marks"));
        std::fs::write(dir.join(builds::FILE), &was).unwrap();
        std::fs::write(dir.join(builds::KEPT), builds::BUILT_IN).unwrap();
        let known = Known::read(&dir, None, &fields());
        assert!(known.list.is_some() && known.list_at < i64::MAX && known.picks_at < i64::MAX);
        p.rescue_picks_with(&known);
        p.migrate_picks(1);
        let done = std::fs::read_to_string(dir.join(builds::FILE)).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(COPY)).unwrap(), was, "the copy is what 2.3.0 left");
        // Started again – even without the switch kept, the marks say all is done.
        let mut again = poe2(builds::read_picks(&done));
        again.dir = dir.clone();
        assert!(!again.rescue_picks_with(&Known::read(&dir, None, &fields())));
        again.migrate_picks(2);
        assert_eq!(again.picks, p.picks);
        assert!(again.picks["Me"].builds[slug].ticked.contains("n:77"));
        assert_eq!(std::fs::read_to_string(dir.join(COPY)).unwrap(), was);
        let _ = std::fs::remove_dir_all(&dir);
        // The switch is asked first, and it runs before anything else looks at the ticks.
        let src = include_str!("mod.rs");
        assert!(src.find("state.lock().rescue_picks();").unwrap() < src.find("state.lock().migrate_picks(crate::clock::now_ms());").unwrap());
        for lang in ["de", "en", "fr"] {
            assert!(hint(lang).starts_with("🔄 ") && hint(lang).len() < 90);
        }
    }

    /// The hint waits for the game and comes once.
    #[test]
    fn the_hint_comes_once_in_the_game() {
        let mut p = Poe2::for_test();
        p.x.picks_hint = true;
        p.x.unseen = true;
        p.game_running = true;
        p.picks_hint_now(1_000);
        assert!(p.notes.is_empty() && p.x.picks_hint, "not seen: waits");
        p.x.unseen = false;
        p.picks_hint_now(2_000);
        assert_eq!(p.notes.iter().filter(|n| n.0 == hint("de")).count(), 1);
        p.notes.clear();
        p.picks_hint_now(3_000);
        assert!(p.notes.is_empty());
    }

    /// An update without internet: the older kept list does not win over the one built in.
    #[test]
    fn an_older_kept_list_does_not_win() {
        let dir = std::env::temp_dir().join(format!("loyd-oldlist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(builds::BUILT_IN).unwrap();
        v["builds"].as_array_mut().unwrap().truncate(20);
        for (day, n) in [("2026-12-04", 28), ("2026-12-25", 20), ("2027-01-03", 20)] {
            v["datum"] = day.into();
            std::fs::write(dir.join(builds::KEPT), v.to_string()).unwrap();
            assert_eq!(Builds::load(&dir, &fields()).builds.iter().filter(|b| b.v10 != "vorschau").count(), n, "{day}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
