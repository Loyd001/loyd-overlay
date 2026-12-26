//! Umbau, Teil C (Loyd, 20.12.): the Vorführ-Modus – for recordings (TikTok) without the game. Every overlay
//! that is on shows fixed, real-looking example data: act 2, the character „Loyd“, the Infernalist build, a
//! boss, a map running, the race, gems, the XP bar, the build plan, an item check.
//!
//! - Only in memory: never kept, so every start begins with it off.
//! - Only the output is replaced: the player's own state is swapped out for a moment while the example's
//!   state is drawn and swapped back at once (`Shadow`) – nothing of the player's is changed or written.
//! - While it runs: the log (Client.txt) is not read, nothing is sent (no heartbeat, no act times, no
//!   Discord status); see `blocks`.
//! - A small „Beispiel“ mark on every overlay, which can be hidden for the recording – only while it runs.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use serde_json::{json, Value};

use super::run::{ActBest, Best, Run, Split};
use super::{builds, language, passives, route, Poe2, Session};

static ON: AtomicBool = AtomicBool::new(false);
static BADGE: AtomicBool = AtomicBool::new(true);
static SINCE: AtomicI64 = AtomicI64::new(0);
/// The item window should show the example item (once after switching on, or on the button).
static ITEM_ASK: AtomicBool = AtomicBool::new(false);

/// The example's character, area and build.
pub const CHAR: &str = "Loyd";
pub const AREA: &str = "G2_7";
pub const BUILD: &str = "minion-army-infernalist";
/// The example's play time when it was switched on (it runs on from there): 1:04:12.
const BASE_MS: i64 = 64 * 60_000 + 12_000;
/// Act 1 done at 38:05 – Loyd's act 1 took 40:20: „2 Min schneller“.
const SPLIT_1: i64 = 38 * 60_000 + 5_000;
const LOYD_1: i64 = 40 * 60_000 + 20_000;

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// On or off. On: the mark shows again and the item window shows the example once.
/// Off: everything as before (nothing was changed, only the output replaced).
pub fn set(on: bool, now: i64) {
    if on {
        SINCE.store(now, Ordering::Relaxed);
        BADGE.store(true, Ordering::Relaxed);
    }
    ITEM_ASK.store(on, Ordering::Relaxed);
    ON.store(on, Ordering::Relaxed);
}

/// When it was switched on (ms), 0 while off.
pub fn since() -> i64 {
    if on() { SINCE.load(Ordering::Relaxed) } else { 0 }
}

/// The „Beispiel“ mark: only while it runs.
pub fn badge() -> bool {
    on() && BADGE.load(Ordering::Relaxed)
}

pub fn set_badge(show: bool) {
    BADGE.store(show, Ordering::Relaxed);
}

/// „Item-Check zeigen“: the item window shows the example (only while it runs).
pub fn ask_item() {
    ITEM_ASK.store(on(), Ordering::Relaxed);
}

pub fn take_item_ask() -> bool {
    on() && ITEM_ASK.swap(false, Ordering::Relaxed)
}

/// Whether anything is blocked now: reading the log, sending (heartbeat, act times, Discord status).
pub fn blocks() -> bool {
    on()
}

/// The overlay pages' calls that still work while it runs: the look, the places, the windows, the settings and
/// the Vorführ-Modus itself. Every other press (a step, the build, the clock …) does nothing.
pub const MAY: [&str; 19] = [
    "/poe2/ui", "/poe2/drag", "/poe2/partresize", "/poe2/size", "/poe2/scale", "/poe2/layout", "/poe2/item/close", "/poe2/item/drag",
    "/poe2/item/size", "/poe2/settings", "/poe2/features", "/poe2/glossaryToggle", "/poe2/lang", "/poe2/cheat", "/poe2/discord",
    "/poe2/cardpanel", "/poe2/cardset", "/poe2/openapp", "/poe2/demo",
];

pub fn may(path: &str) -> bool {
    MAY.contains(&path)
}

/// What the pages need to know: on, and the mark.
pub fn json() -> Value {
    json!({ "on": on(), "badge": badge() })
}

/// The example item for the item check, in the game's words (the game's language).
pub fn item_text(lang: &str) -> &'static str {
    match lang {
        "de" => "Gegenstandsklasse: Stiefel\nSeltenheit: Selten\nAschen-Schritt\nSeidenschuhe\n--------\nEnergieschild: 46 (augmentiert)\n--------\nErfordert: Stufe 20, 28 Int\n--------\nGegenstandsstufe: 24\n--------\n+38 zu maximalem Leben\n+31% zu Feuerwiderstand\n25% erhöhte Bewegungsgeschwindigkeit\n+14 zu Intelligenz\n",
        _ => "Item Class: Boots\nRarity: Rare\nAsh Stride\nSilk Slippers\n--------\nEnergy Shield: 46 (augmented)\n--------\nRequires: Level 20, 28 Int\n--------\nItem Level: 24\n--------\n+38 to maximum Life\n+31% to Fire Resistance\n25% increased Movement Speed\n+14 to Intelligence\n",
    }
}

/// The example's own boots (worn): the item check compares with them – „better than what you have“.
pub fn worn_text(lang: &str) -> &'static str {
    match lang {
        "de" => "Gegenstandsklasse: Stiefel\nSeltenheit: Magisch\nSeidenschuhe des Läufers\n--------\nEnergieschild: 22\n--------\nGegenstandsstufe: 11\n--------\n+12 zu maximalem Leben\n10% erhöhte Bewegungsgeschwindigkeit\n",
        _ => "Item Class: Boots\nRarity: Magic\nRunner's Silk Slippers\n--------\nEnergy Shield: 22\n--------\nItem Level: 11\n--------\n+12 to maximum Life\n10% increased Movement Speed\n",
    }
}

/// The player's state the example takes the place of while it is drawn. `swap` twice: exactly as before.
#[derive(Default)]
pub struct Shadow {
    run: Run,
    best: Best,
    progress: route::Progress,
    picks: builds::Picks,
    passives: passives::Points,
    session: Option<Session>,
    build_picker: bool,
    picker_all: bool,
    build_flash: i64,
    miss_warning: Option<Value>,
    act_done: Option<(super::run::ActDone, i64)>,
    callout: Option<(String, i64)>,
    log_path: Option<std::path::PathBuf>,
    game_running: bool,
    item: Option<Value>,
    missed: Vec<Value>,
    loyd: BTreeMap<u32, (i64, i64)>,
    loyd_stand: i64,
    boss_deaths: Option<(String, u32)>,
    worn: BTreeMap<String, BTreeMap<String, String>>,
    others: BTreeMap<String, Run>,
    furthest: BTreeMap<String, usize>,
    endgame_done: BTreeMap<String, super::endgame::Mine>,
    auto_tick: Option<(usize, i64)>,
    gear_setup: Option<super::gearsetup::Run>,
    ctx_closed: Option<(Vec<String>, Option<i64>)>,
    log_help: Option<&'static str>,
    fullscreen: bool,
    in_menu: bool,
    unconfirmed: bool,
    report_done: Option<(String, String)>,
    item_item: Option<super::items::Item>,
    item_price: Option<Value>,
    item_example: bool,
    item_upgraded: Option<String>,
    price_filters: Vec<super::price::Filter>,
    example_until: i64,
    joined: BTreeSet<String>,
}

impl Shadow {
    fn swap(&mut self, p: &mut Poe2) {
        use std::mem::swap;
        swap(&mut self.run, &mut p.run);
        swap(&mut self.best, &mut p.best);
        swap(&mut self.progress, &mut p.progress);
        swap(&mut self.picks, &mut p.picks);
        swap(&mut self.passives, &mut p.passives);
        swap(&mut self.session, &mut p.session);
        swap(&mut self.build_picker, &mut p.build_picker);
        swap(&mut self.picker_all, &mut p.picker_all);
        swap(&mut self.build_flash, &mut p.build_flash);
        swap(&mut self.miss_warning, &mut p.miss_warning);
        swap(&mut self.act_done, &mut p.act_done);
        swap(&mut self.callout, &mut p.callout);
        swap(&mut self.log_path, &mut p.log_path);
        swap(&mut self.game_running, &mut p.game_running);
        swap(&mut self.item, &mut p.item);
        let x = &mut p.x;
        swap(&mut self.missed, &mut x.missed);
        swap(&mut self.loyd, &mut x.loyd);
        swap(&mut self.loyd_stand, &mut x.loyd_stand);
        swap(&mut self.boss_deaths, &mut x.boss_deaths);
        swap(&mut self.worn, &mut x.worn);
        swap(&mut self.others, &mut x.others);
        swap(&mut self.furthest, &mut x.furthest);
        swap(&mut self.endgame_done, &mut x.endgame_done);
        swap(&mut self.auto_tick, &mut x.auto_tick);
        swap(&mut self.gear_setup, &mut x.gear_setup);
        swap(&mut self.ctx_closed, &mut x.ctx_closed);
        swap(&mut self.log_help, &mut x.log_help);
        swap(&mut self.fullscreen, &mut x.fullscreen);
        swap(&mut self.in_menu, &mut x.in_menu);
        swap(&mut self.unconfirmed, &mut x.unconfirmed);
        swap(&mut self.report_done, &mut x.report_done);
        swap(&mut self.item_item, &mut x.item_item);
        swap(&mut self.item_price, &mut x.item_price);
        swap(&mut self.item_example, &mut x.item_example);
        swap(&mut self.item_upgraded, &mut x.item_upgraded);
        swap(&mut self.price_filters, &mut x.price_filters);
        swap(&mut self.example_until, &mut x.example_until);
        swap(&mut self.joined, &mut x.joined);
    }
}

/// The class as the log of a game in that language names it.
fn class_word(lang: &str) -> &'static str {
    match lang {
        "en" => "Infernalist",
        "fr" => "Infernaliste",
        _ => "Infernalistin",
    }
}

impl Poe2 {
    /// The example's state, made anew for `now` (`since`: when the Vorführ-Modus was switched on).
    pub fn showcase(&self, now: i64, since: i64) -> Shadow {
        let lang = language(&self.dir);
        let ran = (now - since).max(0);
        let area = self.route.areas.iter().find(|a| a.id == AREA);
        let mut run = Run {
            character: Some(CHAR.into()),
            class: Some(class_word(&lang).into()),
            level: 21,
            act: 2,
            area_id: Some(AREA.into()),
            area_name: area.and_then(|a| a.name.get(&lang).map(str::to_string)),
            area_level: area.and_then(|a| a.level).unwrap_or(22),
            town: Some("G2_town".into()),
            deaths: 1,
            started_at: Some(now - BASE_MS - ran - 6 * 60_000),
            splits: vec![Split { act: 1, at: SPLIT_1 }],
            active_ms: BASE_MS + ran,
            last_at: Some(now),
            measured_from: 1,
            area_at: Some(now - 40_000),
            ..Run::default()
        };
        // Where in act 2 each area was first entered (the best's „at this point“).
        let act2: Vec<&route::Area> = self.route.areas.iter().filter(|a| a.act == 2 && !a.town).collect();
        let here = act2.iter().position(|a| a.id == AREA).unwrap_or(0);
        let mut marks = BTreeMap::new();
        for (i, a) in act2.iter().take(here + 1).enumerate() {
            marks.insert(a.id.clone(), SPLIT_1 + 60_000 + i as i64 * 3 * 60_000);
        }
        run.act_areas.insert(2, marks.clone());
        // The best: act 1 a little slower, act 2 at this point a little slower too (green on the clock).
        let mut best = Best::default();
        best.splits.insert(1, SPLIT_1 + 85_000);
        best.acts.insert(1, ActBest { ms: SPLIT_1 + 85_000, character: Some(CHAR.into()), areas: BTreeMap::new() });
        best.acts.insert(2, ActBest { ms: 41 * 60_000, character: Some(CHAR.into()), areas: marks.into_iter().map(|(k, v)| (k, v - SPLIT_1 + 70_000)).collect() });
        // The campaign up to here done – one reward of act 2 left (Keth), for „Nicht verpassen“.
        let mut progress = route::Progress::default();
        let at = self.route.areas.iter().position(|a| a.id == AREA).unwrap_or(0);
        for a in self.route.areas.iter().take(at) {
            for st in &a.steps {
                progress.set(CHAR, &st.id, true);
            }
            for r in a.rewards.iter().filter(|r| a.id != "G2_4_1" || !r.permanent) {
                progress.set(CHAR, &r.id, true);
            }
        }
        let mut picks = builds::Picks::default();
        let mut pick = builds::Pick { slug: Some(BUILD.into()), ..Default::default() };
        let mut prog = builds::Progress::default();
        prog.trials_done.insert(1);
        pick.builds.insert(BUILD.into(), prog);
        picks.insert(CHAR.into(), pick);
        let mut loyd = BTreeMap::new();
        loyd.insert(1, (LOYD_1, LOYD_1));
        loyd.insert(2, (40 * 60_000, LOYD_1 + 40 * 60_000));
        // Left Keth with its reward not taken: „Nicht verpassen“.
        let miss_warning = self.route.areas.iter().find(|a| a.id == "G2_4_1").map(|a| {
            let items: Vec<&str> = a.rewards.iter().filter(|r| r.permanent).filter_map(|r| r.text.get(&lang)).collect();
            json!({ "area": a.name.get(&lang).unwrap_or("Keth"), "areaId": a.id, "items": items })
        });
        let mut worn = BTreeMap::new();
        if let Some(w) = super::items::parse(worn_text(&lang)) {
            worn.insert(CHAR.to_string(), BTreeMap::from([(w.slot_key(1), worn_text(&lang).to_string())]));
        }
        // The item check: the example boots, never kept as worn.
        let item_item = super::items::parse(item_text(&lang));
        Shadow {
            run,
            best,
            progress,
            picks,
            log_path: Some(std::path::PathBuf::from("Client.txt")),
            game_running: true,
            loyd,
            item_item,
            item_example: true,
            miss_warning,
            worn,
            ..Shadow::default()
        }
    }

    /// What the overlay pages get while the Vorführ-Modus runs: the example's state, drawn with the
    /// player's layout; every one-time note, update or loyd.gg line quiet. The player's state is the same after.
    pub fn showcase_state(&mut self, now: i64, since: i64) -> Value {
        let mut sh = self.showcase(now, since);
        sh.swap(self);
        let mut v = self.state_json(now);
        sh.swap(self);
        // A map running (Karten-Tracker) and the endgame plan, as „Beispiel zeigen“ has them.
        let until = self.x.example_until;
        // (its map has run 3 minutes when switched on, and runs on)
        self.x.example_until = since + 120_000;
        v["maps"] = self.maps_example(now);
        self.x.example_until = until;
        v["maps"]["example"] = json!(false);
        v["endgame"] = self.endgame_example();
        v["endgameNow"] = json!(false);
        for k in ["tip", "updateReady", "actDone", "logHelp", "newStrip", "reportDone", "gearSetup", "support", "context", "buildBack", "buildNote", "remote", "tour", "lastActDone"] {
            v[k] = Value::Null;
        }
        for k in ["filterTodo", "foldTip", "drops", "moreHint", "coach", "tourNews", "bfNews", "updateLong", "gearOffer", "hasRecap", "raceLive", "resetArmed", "fullscreen", "unnamed", "waiting", "inMenu", "preview"] {
            v[k] = json!(false);
        }
        v["marks"] = json!([]);
        // The race shows also where it is switched off in the settings (a new install's start): its overlay decides.
        v["loyd"] = json!({ "1": { "ms": LOYD_1, "total": LOYD_1 }, "2": { "ms": 40 * 60_000, "total": LOYD_1 + 40 * 60_000 } });
        v["raceOn"] = json!(true);
        v["live"] = json!({ "live": false });
        v["autoTick"] = Value::Null;
        v["demo"] = json();
        v["demo"]["on"] = json!(true);
        v
    }

    /// The item window's state while it runs: the example boots.
    pub fn showcase_item(&mut self, now: i64, since: i64) -> Value {
        let mut sh = self.showcase(now, since);
        sh.swap(self);
        self.item = self.item_card();
        let mut v = self.item_json();
        self.item = None;
        sh.swap(self);
        v["support"] = Value::Null;
        v["closeHint"] = json!(false);
        v["demo"] = json!({ "on": true, "badge": badge() });
        // Another number than the player's: the window draws the example at once (and the player's item after).
        // (-1 is the window's own start value)
        v["seq"] = json!(-2);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{builds, route};

    /// A player's state with the real route, builds and bosses: "Testhexe" in Grelwood.
    fn player() -> Poe2 {
        let mut p = Poe2::for_test();
        p.route = route::Route::from_json(route::BUILT_IN_ROUTE, &serde_json::from_str(route::BUILT_IN_FIELDS).unwrap()).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.bosses = super::super::bosses::Bosses::parse(super::super::bosses::BUILT_IN, &serde_json::from_str(super::super::bosses::BUILT_IN_FIELDS).unwrap(), super::super::bosses::SITES[1]).unwrap();
        p.run.character = Some("Testhexe".into());
        p.run.class = Some("Witch".into());
        p.run.level = 16;
        p.run.act = 1;
        p.run.area_id = Some("G1_5".into());
        p.run.area_level = 15;
        p.run.started_at = Some(1_000);
        p.run.splits.push(Split { act: 1, at: 5_000 });
        p.progress.set("Testhexe", "a-step", true);
        p.x.loyd.insert(3, (1, 2));
        p.x.worn.entry("Testhexe".into()).or_default().insert("boots".into(), "x".into());
        p.miss_warning = Some(json!({ "area": "Grelwood", "items": ["Buch"] }));
        p
    }

    const NOW: i64 = 1_800_000_000_000;

    /// Switching it on and off changes nothing of the player's: the state is the same, byte for byte.
    #[test]
    fn showcase_leaves_the_players_state_as_it_was() {
        let mut p = player();
        // `hasRecap` looks into the folder every test shares (another test may write a recap meanwhile): left out here.
        let state = |p: &Poe2| {
            let mut v = p.state_json(NOW);
            v["hasRecap"] = json!(null);
            v.to_string()
        };
        let before = state(&p);
        let run = serde_json::to_string(&p.run).unwrap();
        let (progress, picks, worn, loyd) = (format!("{:?}", p.progress.0), format!("{:?}", p.picks), format!("{:?}", p.x.worn), format!("{:?}", p.x.loyd));
        for k in 0..3 {
            let v = p.showcase_state(NOW + k * 1_000, NOW - 60_000);
            assert_eq!(v["run"]["character"], CHAR);
            let _ = p.showcase_item(NOW, NOW - 60_000);
        }
        assert_eq!(state(&p), before, "the player's state is the same after");
        assert_eq!(serde_json::to_string(&p.run).unwrap(), run);
        assert_eq!(format!("{:?}", p.progress.0), progress);
        assert_eq!(format!("{:?}", p.picks), picks);
        assert_eq!(format!("{:?}", p.x.worn), worn);
        assert_eq!(format!("{:?}", p.x.loyd), loyd);
        assert!(p.item.is_none() && p.x.item_item.is_none() && p.x.example_until == 0);
    }

    /// What the overlays show: act 2, Loyd, the Infernalist, a boss, the XP bar, a map running, the race 2 min ahead.
    #[test]
    fn showcase_shows_the_whole_example() {
        let mut p = player();
        let v = p.showcase_state(NOW, NOW - 30_000);
        assert_eq!(v["run"]["character"], "Loyd");
        assert_eq!(v["run"]["act"], 2);
        assert_eq!(v["area"]["id"], AREA);
        assert!(v["area"]["bossBox"].as_array().is_some_and(|b| !b.is_empty()), "a boss box: {}", v["area"]);
        assert_eq!(v["build"]["slug"], BUILD, "{}", v["build"]);
        assert!(v["build"]["gems"].is_object() || v["build"]["gems"].is_array() || v["build"]["gem"].is_object(), "gems: {}", v["build"]);
        assert_eq!(v["xpbar"]["level"], 21);
        assert_eq!(v["xpbar"]["area"], 22);
        assert_eq!(v["maps"]["now"]["inside"], true);
        assert!(v["maps"]["now"]["ms"].as_i64().unwrap() >= 3 * 60_000 + 30_000, "the map runs on");
        // The endgame plan as „Beispiel zeigen“ draws it (none without loyd.gg's plan, as in this test).
        assert!(v["endgame"].is_object() || p.x.endgame.steps.is_empty());
        assert_eq!(v["endgameNow"], false, "the campaign parts show");
        // The race: Loyd's act 1 against the example's – about 2 minutes faster.
        let loyd = v["loyd"]["1"]["total"].as_i64().unwrap();
        let mine = v["run"]["splits"][0]["at"].as_i64().unwrap();
        assert_eq!((loyd - mine + 30_000) / 60_000, 2);
        assert!(v["elapsed"].as_i64().unwrap() >= 64 * 60_000 + 30_000, "the clock runs on from 1:04:12");
        assert!(v["count"]["done"].as_u64().unwrap() > 0);
        // Nothing of loyd.gg, no one-time notes.
        for k in ["tip", "updateReady", "remote", "context", "support", "gearSetup", "buildBack", "actDone", "logHelp"] {
            assert!(v[k].is_null(), "{k}: {}", v[k]);
        }
        for k in ["coach", "tourNews", "bfNews", "drops", "filterTodo", "gearOffer", "hasRecap", "inMenu", "unnamed"] {
            assert_eq!(v[k], false, "{k}");
        }
        assert_eq!(v["live"]["live"], false);
        assert!(v["missWarning"]["items"].as_array().is_some_and(|i| !i.is_empty()), "Nicht verpassen: {}", v["missWarning"]);
        assert_eq!(v["demo"]["on"], true);
        assert_eq!(v["chars"].as_array().map(|c| c.len()), Some(1), "only Loyd, none of the player's characters: {}", v["chars"]);
        assert!(!v.to_string().contains("Testhexe"), "nothing of the player's");
    }

    /// The item check's example: the boots, in the game's language; never kept as worn.
    #[test]
    fn showcase_item_is_the_example() {
        let mut p = player();
        let (no, worn) = (p.x.item_no, format!("{:?}", p.x.worn));
        let v = p.showcase_item(NOW, NOW);
        assert_eq!(v["seq"], -2);
        let name = v["item"]["name"].as_str().unwrap_or("");
        assert!(name == "Aschen-Schritt" || name == "Ash Stride", "{}", v["item"]);
        assert!(v["item"]["worn"].is_object() || v["item"].to_string().contains("Seidenschuhe des Läufers") || v["item"].to_string().contains("Runner"), "compared with the example's own boots: {}", v["item"]);
        assert!(super::super::items::parse(worn_text("de")).is_some() && super::super::items::parse(worn_text("en")).is_some());
        assert_eq!(p.x.item_no, no);
        assert_eq!(format!("{:?}", p.x.worn), worn);
        assert!(super::super::items::parse(item_text("de")).is_some() && super::super::items::parse(item_text("en")).is_some());
    }

    /// Umbau, Teil D in the app: only what Client.txt says (the area) – in a town or hideout no boss and no
    /// „Nicht verpassen“, gems and the XP bar stay; in a map the map tracker; „Immer“ shows it everywhere.
    #[test]
    fn only_when_it_fits_by_the_area() {
        let mut p = player();
        let at = |p: &mut Poe2, id: &str| p.run.area_id = Some(id.into());
        at(&mut p, "G1_town");
        assert!(!p.part_relevant("miss") && !p.part_relevant("boss"));
        assert!(p.part_relevant("gems") && p.part_relevant("xp") && p.part_relevant("bar") && p.part_relevant("quest"));
        at(&mut p, "G1_hideout_1");
        assert!(!p.part_relevant("miss"));
        at(&mut p, "G1_5");
        assert!(p.part_relevant("miss") && !p.part_relevant("endgame") && !p.part_relevant("egplan"));
        at(&mut p, "MapSwampTower");
        assert!(p.part_relevant("endgame"), "in a map always the map tracker");
        assert!(!p.part_relevant("egplan"), "the plan only once in the endgame");
        // „Immer“: everywhere.
        at(&mut p, "G1_town");
        p.x.layout.set_fit("miss", false);
        assert!(p.part_relevant("miss"));
        // The Vorführ-Modus shows every overlay that is on (parts::sync, not part_relevant) – of two sharing a place
        // (campaign and endgame, 2.3.0) only the one that fits now.
        assert!(include_str!("parts.rs").contains(concat!("lay.is_on(p) && shows(&lay, p, super::demo::on(),", " &|q| s.part_relevant(q))")));
    }

    /// Loyd, 20.12.: the switch in the Alt+E panel too – the same call (so the same locks), small and named clearly,
    /// in DE/EN/FR; the panel reads whether it runs from its own state.
    #[test]
    fn the_panel_has_the_switch_too() {
        let c = include_str!("../control.html");
        assert!(c.contains("/poe2/demo?on=") && c.contains("/poe2/demo?badge=") && c.contains("/poe2/demo?item=1"));
        for t in ["title: \"Vorführ-Modus\"", "title: \"Demo mode\"", "title: \"Mode démo\""] {
            assert!(c.contains(t), "{t}");
        }
        assert!(c.contains("data-tip=\"ctDemo\"") && c.contains("data-tip=\"ctDemoBadge\"") && c.contains("data-tip=\"ctDemoItem\""));
        assert!(include_str!("server.rs").contains("\"showcase\": super::demo::json() }))"));
        assert!(may("/poe2/demo") && may("/poe2/layout"), "the panel's own calls still work while it runs");
    }

    /// While it runs: no log read, nothing sent, no press on an example changes anything, never kept.
    #[test]
    fn showcase_blocks_reading_sending_and_presses() {
        let src = |f: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/loyd").join(f)).unwrap().replace("\r\n", "\n");
        let m = src("poe2/mod.rs");
        assert!(m.contains("let log_off = demo::blocks();\n        if !log_off && tail.is_none()"), "no new log found while it runs");
        assert!(m.contains("if let Some(t) = tail.as_mut().filter(|_| !log_off) {\n            match t.read_new()"), "no line read while it runs");
        assert!(m.contains("pub fn scan_asc(state: &Arc<Mutex<Poe2>>) {\n    // Umbau, Teil C: no reading of the log while the Vorführ-Modus runs.\n    if demo::blocks() {\n        return;"));
        assert!(m.contains("if demo::on() && matches!(action, keys::Action::StartPause | keys::Action::Split | keys::Action::Reset)"));
        let hb = src("heartbeat.rs");
        assert!(hb.contains("fn send(body: &Value, me: &str) -> bool {\n    // Umbau, Teil C: no heartbeat while the Vorführ-Modus runs.\n    if crate::loyd::poe2::demo::blocks() {\n        return false;"));
        assert!(src("discord.rs").contains("crate::loyd::remote::off(\"discord\") || crate::loyd::poe2::demo::blocks() { Mode::Off }"));
        assert!(src("poe2/hints.rs").contains("if super::demo::blocks() {\n        return Err("));
        let sv = src("poe2/server.rs");
        assert!(sv.contains("if super::demo::on() && !super::demo::may(path) {\n                return respond("));
        assert!(sv.contains("// Umbau, Teil C: the example's clock is no clock of the player's.\n            if super::demo::on() {"));
        // Only the look and the places: never a step, the build, the clock, the gear.
        for p in ["/poe2/check", "/poe2/build", "/poe2/missed", "/poe2/endgame", "/poe2/char", "/poe2/restart", "/poe2/item/wear", "/poe2/gear", "/poe2/context", "/poe2/watch", "/poe2/report", "/poe2/dismiss"] {
            assert!(!may(p), "{p}");
        }
        for p in ["/poe2/layout", "/poe2/drag", "/poe2/ui", "/poe2/demo", "/poe2/item/close"] {
            assert!(may(p), "{p}");
        }
        // The main window: the switch in the editor, the line on the start page, its words in DE/EN/FR, small symbols.
        let hub = src("hub.html");
        assert!(hub.contains("`<div class=\"edside\">${demoBox()}") && hub.contains("return demoLine() + tidyAsk() + dropLine() + `<div class=\"hello\">"));
        assert!(hub.contains("call(`/poe2/demo?on=${d.demo}`)") && hub.contains("call(`/poe2/demo?badge=${d.demobadge}`)"));
        assert_eq!(hub.matches("demo: { title: ").count(), 3, "DE, EN, FR");
        assert!(hub.contains(".demobox .ico, .demoline .ico { width: 16px; height: 16px;"));
        // The mark on every overlay and on the item window – only while it runs and not hidden.
        assert!(src("poe2/page.html").contains("$(\"demoB\").hidden = !(s.demo && s.demo.badge && PART !== \"knob\" && !preview);"));
        assert!(src("poe2/item.html").contains("$(\"demoB\").hidden = !(s.demo && s.demo.badge && s.item);"));
        // Never kept: demo.rs writes no setting and no file.
        let d = src("poe2/demo.rs");
        let body = &d[..d.find("#[cfg(test)]").unwrap()];
        assert!(!body.contains("set_setting") && !body.contains("atomic_file") && !body.contains("fs::write"));
    }

    /// Only this test switches the global flag (the others never look at it).
    #[test]
    fn on_off_blocks_and_mark_only_while_on() {
        set(false, 0);
        assert!(!blocks() && !badge() && since() == 0);
        set(true, 1_000);
        assert!(blocks() && badge() && since() == 1_000);
        assert!(take_item_ask(), "the item window shows the example once");
        assert!(!take_item_ask());
        ask_item();
        assert!(take_item_ask());
        set_badge(false);
        assert!(!badge() && json()["badge"] == false);
        set(false, 2_000);
        assert!(!blocks() && !badge() && !take_item_ask());
        set_badge(true);
        assert!(!badge(), "the mark never shows while it is off");
        // On again: the mark is back.
        set(true, 3_000);
        assert!(badge());
        set(false, 4_000);
    }
}
