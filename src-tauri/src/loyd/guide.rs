//! Showing what the app can do: the first-time introduction per game, the
//! page "Was kann die App?", NEU after an update until a function is used,
//! "Wusstest du schon?" tips on the PoE2 card, and our own dark note window
//! ("Was ist neu?", "Deine Daten wurden wiederhergestellt").
//!
//! The functions: `src/data/features.json`; the tips:
//! `src/data/poe2/tips.json` (a line there, no code). What the player has
//! seen and used: `loyd-guide.json` in the app's folder (backed up).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const FEATURES: &str = include_str!("../../../src/data/features.json");
pub const TIPS: &str = include_str!("../../../src/data/poe2/tips.json");
pub const FILE: &str = "loyd-guide.json";
/// Settings → "Einführung erneut zeigen": a new value each press.
pub const INTRO_AGAIN_KEY: &str = "loyd.introAgain";
/// Settings → tips on the PoE2 card (on unless "false").
pub const TIPS_KEY: &str = "loyd.poe2.tips";
/// The version before the guide existed (players updating from it see
/// what came after as NEU).
const BEFORE_GUIDE: &str = "2.1.17";
/// 2.1.36: files only a player who used the app has (a run, ticks, a meter's bests).
const PLAYED: [&str; 4] = ["poe2-run.json", "poe2-progress.json", "personal_bests.json", "character_sheets.json"];
/// A tip: this long on the card, then a pause; at most this often each.
const TIP_SHOWN_MS: i64 = 25_000;
const TIP_PAUSE_MS: i64 = 8 * 60_000;
const TIP_MAX: u32 = 3;
/// The introduction's cards at most.
pub const INTRO_MAX: usize = 6;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Feature {
    pub id: String,
    pub game: String,
    pub icon: String,
    pub status: String,
    pub since: String,
    pub intro: bool,
    pub mark: Option<String>,
    /// 2.1.36: its section in "Was kann die App?" (campaign, trade, endgame,
    /// help, meter).
    pub cat: Option<String>,
    /// false: not in the overview (only its NEU mark).
    pub list: Option<bool>,
    pub title: BTreeMap<String, String>,
    pub text: BTreeMap<String, String>,
    /// An introduction card with a choice to tap ("look": Kompakt, Normal,
    /// Alles and the Alt-Tab question; "filter": install the loot filter).
    pub choice: Option<String>,
    /// 2.1.27: at most six introduction cards, in this order, with their own
    /// words (the tile in "Was kann die App?" keeps title and text).
    #[serde(rename = "introOrder")]
    pub intro_order: Option<u32>,
    #[serde(rename = "introTitle")]
    pub intro_title: BTreeMap<String, String>,
    #[serde(rename = "introText")]
    pub intro_text: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Tip {
    pub id: String,
    pub feature: String,
    pub text: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Saved {
    pub intro_seen: Vec<String>,
    pub used: Vec<String>,
    pub tips_shown: BTreeMap<String, u32>,
    pub version_before: String,
    pub version_now: String,
    /// 2.1.32: "Erster Start in 20 Sekunden" on the card, until done or skipped.
    pub coach: bool,
    /// 2.1.36: the first start's three questions (language, game, Einfach or
    /// Profi) still to ask – a new install only.
    pub setup: bool,
    /// "🆕 X neue Funktionen – ansehen": closed for this version.
    pub strip_closed: String,
    /// 2.1.37b (TEST-29: the strip and the tips stayed in the mini infos): game
    /// starts since this version came – the strip goes after `AUTO_OFF_STARTS`.
    pub starts_since_update: u32,
    /// Game starts in all – the tips go after `AUTO_OFF_STARTS`.
    pub starts: u32,
    /// The tips closed with × (for good).
    pub tips_off: bool,
    /// 2.1.38: the short tour (4 steps in the game: Was jetzt?, Item-Check,
    /// Build, Funktionen) seen or skipped. Not set: a new install sees it after
    /// the first start's questions, a player from before once after the update.
    pub tour_done: bool,
    /// 2.1.39: the hint „Neu: Tour ansehen?“ answered – or not needed (the big tour seen).
    /// Not set with `tour_done`: a player who saw 2.1.38's small tour gets it once.
    pub tour_news: bool,
    /// 2.1.51 (new players lost in „Einfach“): after the first start's choice the short tour – three
    /// hints (build, gear, item check), each one sentence – instead of the big one. Not set: the big tour
    /// („▶ Tour nochmal ansehen“, „Einführung erneut zeigen“).
    pub tour_short: bool,
}

/// 2.1.38: the tour's steps.
/// 2.1.39: up to six (tour.rs: Ziel, Gebiets-Guide, Item-Check, Build, Funktionen, Knopf).
pub const TOUR_STEPS: u8 = 6;

/// 2.1.37b: the notes for new things go by themselves after this many game starts.
pub const AUTO_OFF_STARTS: u32 = 3;

#[derive(Debug, Default)]
pub struct Guide {
    pub features: Vec<Feature>,
    pub tips: Vec<Tip>,
    pub saved: Saved,
    path: Option<PathBuf>,
    tip_now: Option<(String, i64)>,
    tip_next: i64,
    /// 2.1.38: the tour's step now (0 …), the same for every window.
    tour_step: u8,
}

fn tr(m: &BTreeMap<String, String>, lang: &str) -> String {
    m.get(lang).or_else(|| m.get("de")).cloned().unwrap_or_default()
}

/// "2.1.18" > "2.1.17" (numbers, not text).
pub fn newer(a: &str, b: &str) -> bool {
    let n = |v: &str| v.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    !a.is_empty() && n(a) > n(b)
}

impl Guide {
    /// The lists and what was seen (`dir`: the app's folder; None in tests
    /// that keep nothing). `version`: this app's.
    pub fn new(dir: Option<&Path>, version: &str) -> Self {
        let features = serde_json::from_str::<Value>(FEATURES)
            .ok()
            .and_then(|v| serde_json::from_value(v["features"].clone()).ok())
            .unwrap_or_default();
        let tips = serde_json::from_str::<Value>(TIPS).ok().and_then(|v| serde_json::from_value(v["tips"].clone()).ok()).unwrap_or_default();
        let path = dir.map(|d| d.join(FILE));
        let file: Option<Saved> = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok());
        let mut saved = file.clone().unwrap_or_default();
        if file.is_none() {
            // A player updating from before the guide: what came after is NEU;
            // a new install: nothing is.
            // 2.1.36: a player from before has played (the settings file alone is
            // written by the app's own start, also on a new install – TEST: a fresh
            // folder had it before this ran).
            let existing = dir.is_some_and(|d| PLAYED.iter().any(|f| d.join(f).exists()));
            saved.version_now = if existing { BEFORE_GUIDE.into() } else { version.into() };
            saved.version_before = saved.version_now.clone();
            saved.setup = !existing;
        }
        if saved.version_now != version {
            saved.version_before = std::mem::replace(&mut saved.version_now, version.into());
            saved.starts_since_update = 0;
        }
        let g = Guide { features, tips, saved, path, tip_now: None, tip_next: 0, tour_step: 0 };
        g.save();
        g
    }

    fn save(&self) {
        if let Some(p) = &self.path {
            let _ = crate::atomic_file::write(p, serde_json::to_string_pretty(&self.saved).unwrap_or_default().as_bytes());
        }
    }

    pub fn is_new(&self, f: &Feature) -> bool {
        f.status == "ok" && newer(&f.since, &self.saved.version_before) && !self.saved.used.contains(&f.id)
    }

    /// 2.1.39: used (or declined) once – e.g. "buildFile", "buildFileNo".
    pub fn was_used(&self, id: &str) -> bool {
        self.saved.used.iter().any(|u| u == id)
    }

    /// A function was used: no more NEU, no more tips about it.
    pub fn used(&mut self, id: &str) {
        if !self.saved.used.iter().any(|u| u == id) {
            self.saved.used.push(id.into());
            self.save();
        }
    }

    pub fn intro_seen(&self, game: &str) -> bool {
        self.saved.intro_seen.iter().any(|g| g == game)
    }

    pub fn set_intro_seen(&mut self, game: &str) {
        if !self.intro_seen(game) {
            self.saved.intro_seen.push(game.into());
            self.save();
        }
    }

    pub fn reset_intro(&mut self) {
        self.saved.intro_seen.clear();
        self.save();
    }

    /// 2.1.32: the three boxes on the card ("Erster Start in 20 Sekunden"),
    /// at the first start with PoE2 or again from "Was kann die App?".
    pub fn start_coach(&mut self) {
        self.saved.coach = true;
        // 2.1.51: asked for again – the big tour.
        self.saved.tour_short = false;
        // 2.1.38: "Einführung erneut zeigen" shows the tour again.
        self.saved.tour_done = false;
        self.tour_step = 0;
        self.save();
    }

    /// 2.1.51b (TEST-51: the big tour came after the first start's choice – the card's start called
    /// `start_coach` right after the choice and so took back the short tour): the card's boxes for a
    /// game seen the first time; the tour stays as it is set (after the choice: the short one).
    pub fn start_coach_first(&mut self) {
        if !self.saved.tour_short {
            self.start_coach();
            return;
        }
        self.saved.coach = true;
        self.save();
    }

    /// 2.1.38: the tour's step to show now (None: seen, or the first start's
    /// questions still come first).
    pub fn tour_due(&self) -> Option<u8> {
        (!self.saved.tour_done && !self.saved.setup).then_some(self.tour_step.min(TOUR_STEPS - 1))
    }

    /// "Weiter": the next step; after the last the tour is done.
    pub fn tour_next(&mut self) {
        if self.saved.tour_done {
            return;
        }
        self.tour_step += 1;
        if self.tour_step >= TOUR_STEPS {
            self.tour_skip();
        }
    }

    /// "Überspringen" (or the last step's "Los geht's"): never again by itself.
    pub fn tour_skip(&mut self) {
        self.saved.tour_done = true;
        // 2.1.39: the big tour seen – no hint about it.
        self.saved.tour_news = true;
        self.saved.coach = false;
        self.tour_step = 0;
        self.save();
    }

    /// 2.1.39: „Neu: Tour ansehen?“ – once for a player who saw 2.1.38's small tour.
    pub fn tour_news_due(&self) -> bool {
        self.saved.tour_done && !self.saved.tour_news && !self.saved.setup
    }

    /// 2.1.39: „Ja“ starts the big tour, „Nein“ (or ×) closes the hint; never again.
    pub fn tour_news_answer(&mut self, yes: bool) {
        self.saved.tour_news = true;
        if yes {
            self.start_coach();
        }
        self.save();
    }

    /// 2.1.51: the first start's questions answered or skipped – its tour is the short one (only while
    /// the tour is still to come: a player who saw it gets nothing again).
    pub fn set_tour_short(&mut self) {
        if !self.saved.tour_done && !self.saved.tour_short {
            self.saved.tour_short = true;
            self.save();
        }
    }

    /// 2.1.51: the tour now is the short one (three hints).
    pub fn tour_short(&self) -> bool {
        self.saved.tour_short
    }

    pub fn coach_due(&self) -> bool {
        self.saved.coach
    }

    /// 2.1.36: the first start's questions are still to come.
    pub fn setup_due(&self) -> bool {
        self.saved.setup
    }

    /// The questions answered or skipped (`again`: asked once more, from
    /// "Was kann die App?").
    /// 2.1.51b (TikTok, TEST-51b): „Erster Start nochmal“ – the questions, then the three hints again
    /// (the tour as not seen; after the choice it is the short one again).
    pub fn first_start_again(&mut self) {
        self.saved.setup = true;
        self.saved.tour_done = false;
        self.saved.tour_short = false;
        self.tour_step = 0;
        self.save();
    }

    pub fn set_setup(&mut self, due: bool) {
        if self.saved.setup != due {
            self.saved.setup = due;
            self.save();
        }
    }

    pub fn coach_done(&mut self) {
        if self.saved.coach {
            self.saved.coach = false;
            self.save();
        }
    }

    /// After an update: "🆕 X neue Funktionen – ansehen" once per version
    /// (× or "ansehen" closes it), when this version brought some for `game`.
    pub fn strip(&self, game: &str) -> Value {
        if self.saved.version_before == self.saved.version_now || self.saved.strip_closed == self.saved.version_now || self.saved.starts_since_update > AUTO_OFF_STARTS {
            return Value::Null;
        }
        let n = self.features.iter().filter(|f| (f.game == game || f.game == "all") && f.list != Some(false) && self.is_new(f)).count();
        if n == 0 {
            return Value::Null;
        }
        json!({ "n": n, "version": self.saved.version_now })
    }

    /// 2.1.37b: a game was started (counted for the notes that go by themselves).
    pub fn game_started(&mut self) {
        self.saved.starts = self.saved.starts.saturating_add(1);
        self.saved.starts_since_update = self.saved.starts_since_update.saturating_add(1);
        self.save();
    }

    /// 2.1.37b: × on a tip: no more tips (Settings can bring them back).
    pub fn close_tips(&mut self) {
        self.saved.tips_off = true;
        self.tip_now = None;
        self.save();
    }

    pub fn close_strip(&mut self) {
        self.saved.strip_closed = self.saved.version_now.clone();
        self.save();
    }

    /// The buttons to mark NEU ("share", "search", "features").
    pub fn marks(&self) -> Vec<String> {
        self.features.iter().filter(|f| self.is_new(f)).filter_map(|f| f.mark.clone()).collect()
    }

    /// "Was kann die App?": every function, NEU / BALD.
    pub fn features_json(&self, lang: &str) -> Value {
        let item = |f: &Feature| {
            json!({
                "id": f.id, "game": f.game, "cat": f.cat, "icon": f.icon,
                "title": tr(&f.title, lang), "text": tr(&f.text, lang),
                "badge": if f.status == "bald" { Some("bald") } else if self.is_new(f) { Some("neu") } else { None },
            })
        };
        json!({ "lang": lang, "features": self.features.iter().filter(|f| f.list != Some(false)).map(item).collect::<Vec<_>>() })
    }

    /// The introduction's cards for `game`: at most six (TEST-18: 16 were too
    /// many); everything else is in "Was kann die App?".
    pub fn intro_json(&self, game: &str, lang: &str) -> Value {
        let mut list: Vec<&Feature> = self.features.iter().filter(|f| f.intro && f.game == game && f.status == "ok").collect();
        list.sort_by_key(|f| f.intro_order.unwrap_or(99));
        let pick = |own: &BTreeMap<String, String>, base: &BTreeMap<String, String>| if own.is_empty() { tr(base, lang) } else { tr(own, lang) };
        let cards: Vec<Value> = list
            .into_iter()
            .take(INTRO_MAX)
            .map(|f| json!({ "icon": f.icon, "title": pick(&f.intro_title, &f.title), "text": pick(&f.intro_text, &f.text), "choice": f.choice }))
            .collect();
        json!({ "lang": lang, "game": game, "cards": cards })
    }

    /// The tip to show now on the PoE2 card, if any: only in town, a while
    /// on, then a long pause; each at most `TIP_MAX` times, never about a
    /// function already used.
    pub fn tip(&mut self, lang: &str, in_town: bool, now: i64) -> Option<String> {
        if self.saved.tips_off || self.saved.starts > AUTO_OFF_STARTS {
            return None;
        }
        if let Some((id, until)) = self.tip_now.clone() {
            if now < until && in_town {
                return self.tips.iter().find(|t| t.id == id).map(|t| tr(&t.text, lang));
            }
            self.tip_now = None;
            self.tip_next = now + TIP_PAUSE_MS;
        }
        if !in_town || now < self.tip_next {
            return None;
        }
        let tip = self
            .tips
            .iter()
            .filter(|t| !self.saved.used.contains(&t.feature) && self.saved.tips_shown.get(&t.id).copied().unwrap_or(0) < TIP_MAX)
            .min_by_key(|t| self.saved.tips_shown.get(&t.id).copied().unwrap_or(0))?
            .clone();
        *self.saved.tips_shown.entry(tip.id.clone()).or_default() += 1;
        self.save();
        self.tip_now = Some((tip.id.clone(), now + TIP_SHOWN_MS));
        Some(tr(&tip.text, lang))
    }
}

static GUIDE: OnceLock<Mutex<Guide>> = OnceLock::new();

/// At the start (the app's folder and version).
pub fn init(dir: &Path, version: &str) {
    let _ = GUIDE.set(Mutex::new(Guide::new(Some(dir), version)));
}

/// The guide, when started (tests: an empty one).
pub fn with<T>(f: impl FnOnce(&mut Guide) -> T) -> Option<T> {
    GUIDE.get().map(|g| f(&mut g.lock()))
}

// ---- the dark window: introduction and notes -------------------------

/// Opens our panel window on a path of the local server ("/panel?…"), or
/// closes it (None). Set by the PoE2 module's start (window code stays out
/// of the tests).
pub static PANEL: OnceLock<Box<dyn Fn(Option<&str>) + Send + Sync>> = OnceLock::new();

/// Opens "Was kann die App?" in its own large window, on a game's tab.
pub static FEATURES_WINDOW: OnceLock<Box<dyn Fn(&str) + Send + Sync>> = OnceLock::new();

pub fn open_features(game: &str) {
    if let Some(open) = FEATURES_WINDOW.get() {
        open(game);
    }
}

static NOTE: Mutex<Option<(String, String)>> = Mutex::new(None);

/// The note showing, for the panel.
pub fn note_json() -> Value {
    match &*NOTE.lock() {
        Some((title, text)) => json!({ "title": title, "text": text }),
        None => json!({ "title": null }),
    }
}

/// A note in our own dark window ("Alles klar" closes it). Waits for the
/// window to be possible (at the start the server is not up yet).
pub fn show_note(title: String, text: String) {
    std::thread::spawn(move || {
        for _ in 0..60 {
            if let Some(open) = PANEL.get() {
                std::thread::sleep(std::time::Duration::from_millis(800));
                *NOTE.lock() = Some((title, text));
                open(Some("/panel?mode=note"));
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        crate::loyd::diag::line(&format!("note not shown (no window): {title}"));
    });
}

pub fn close_panel() {
    *NOTE.lock() = None;
    if let Some(open) = PANEL.get() {
        open(None);
    }
}

/// 2.1.36: the first start's three questions in our panel window.
pub fn open_setup() -> bool {
    match PANEL.get() {
        Some(open) => {
            crate::loyd::diag::line("guide: first start questions");
            open(Some("/panel?mode=setup"));
            true
        }
        None => false,
    }
}

/// The introduction for `game` ("poe2" or "aion2").
pub fn open_intro(game: &str) {
    if let Some(open) = PANEL.get() {
        crate::loyd::diag::line(&format!("guide: introduction for {game}"));
        open(Some(&format!("/panel?mode=intro&g={game}")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neu_after_an_update_until_used() {
        let dir = std::env::temp_dir().join(format!("loyd-guide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A new install: nothing is NEU.
        let g = Guide::new(Some(&dir), "2.1.18");
        assert!(g.marks().is_empty());
        std::fs::remove_file(dir.join(FILE)).unwrap();
        // Updated from 2.1.17 (settings there, no guide file yet).
        std::fs::write(dir.join("settings.json"), "{}").unwrap();
        std::fs::write(dir.join("poe2-run.json"), "{}").unwrap();
        let mut g = Guide::new(Some(&dir), "2.1.18");
        assert_eq!(g.marks(), vec!["features".to_string()], "the start page's button is NEU");
        let list = g.features_json("de");
        let badge = |id: &str| list["features"].as_array().unwrap().iter().find(|f| f["id"] == id).unwrap()["badge"].clone();
        assert_eq!(badge("tips"), "neu");
        assert!(list["features"].as_array().unwrap().iter().all(|f| f["id"] != "features"), "not a tile of its own");
        assert_eq!(badge("share"), Value::Null, "older");
        assert_eq!(badge("buildGuide"), "neu", "the build companion came in 2.1.22");
        assert_eq!(badge("priceCheck"), "neu", "the price check came in 2.1.25");
        g.used("features");
        assert!(g.marks().is_empty());
        // Next start, same version: still not NEU; a later version: its own NEU.
        let g2 = Guide::new(Some(&dir), "2.1.18");
        assert!(g2.marks().is_empty() && g2.saved.version_before == "2.1.17");
        let g3 = Guide::new(Some(&dir), "2.1.19");
        assert_eq!(g3.saved.version_before, "2.1.18");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 2.1.32: the strip after an update (once per version, only with new
    /// functions) and the first-start boxes (until done, startable again).
    #[test]
    fn update_strip_once_and_first_start_boxes() {
        let dir = std::env::temp_dir().join(format!("loyd-guide-strip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A new install: no strip.
        let g = Guide::new(Some(&dir), "2.1.31");
        assert!(g.strip("poe2").is_null() && !g.coach_due());
        // Updated to a version with new functions: the strip, with their count.
        let mut g = Guide::new(Some(&dir), "2.1.32");
        let n = g.features.iter().filter(|f| newer(&f.since, "2.1.31") && (f.game == "poe2" || f.game == "all") && f.list != Some(false) && f.status == "ok").count();
        assert!(n >= 3, "2.1.32 brings new functions");
        assert_eq!(g.strip("poe2")["n"].as_u64(), Some(n as u64));
        g.close_strip();
        assert!(g.strip("poe2").is_null());
        // Closed stays closed (the next start of the same version).
        assert!(Guide::new(Some(&dir), "2.1.32").strip("poe2").is_null());
        // 2.1.37b: not closed – it goes by itself after three game starts; the tips too.
        let mut g = Guide::new(Some(&dir), "2.1.33");
        assert!(!g.strip("poe2").is_null() || g.features.iter().all(|f| !newer(&f.since, "2.1.32")), "a new version: the strip again");
        for _ in 0..AUTO_OFF_STARTS {
            g.game_started();
        }
        let strip_after_three = g.strip("poe2");
        g.game_started();
        assert!(g.strip("poe2").is_null(), "gone after {AUTO_OFF_STARTS} starts (was {strip_after_three})");
        assert!(g.tip("de", true, 0).is_none(), "the tips too");
        let mut fresh = Guide::new(None, "2.1.37");
        fresh.close_tips();
        assert!(fresh.tip("de", true, 0).is_none(), "× closes the tips for good");
        // The boxes: due until done; started again from the overview.
        let mut g = Guide::new(Some(&dir), "2.1.32");
        g.start_coach();
        assert!(Guide::new(Some(&dir), "2.1.32").coach_due(), "kept until done");
        // 2.1.36: the three questions: a new install only, until answered.
        assert!(g.setup_due(), "a new install asks");
        g.set_setup(false);
        assert!(!Guide::new(Some(&dir), "2.1.36").setup_due(), "answered: not again");
        // 2.1.38: the tour – after the questions, 4 steps, then never again by itself.
        assert_eq!(g.tour_due(), Some(0));
        for n in 1..TOUR_STEPS {
            g.tour_next();
            assert_eq!(g.tour_due(), Some(n));
        }
        g.tour_next();
        assert_eq!(g.tour_due(), None, "done after the last step");
        assert_eq!(Guide::new(Some(&dir), "2.1.38").tour_due(), None, "kept: not after a restart");
        g.start_coach();
        assert_eq!(g.tour_due(), Some(0), "\"Einführung erneut zeigen\" shows it again");
        g.tour_skip();
        assert_eq!(Guide::new(Some(&dir), "2.1.38").tour_due(), None, "skipped: gone");
        // 2.1.39: the big tour seen – no „Neu: Tour“ hint.
        assert!(!g.tour_news_due());
        // 2.1.39: a player who saw 2.1.38's small tour (tourDone, no tourNews): the hint once;
        // „Ja“ starts the big tour, after it nothing again; „Nein“ – never again.
        let upd39 = std::env::temp_dir().join(format!("loyd-guide-news-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&upd39);
        std::fs::create_dir_all(&upd39).unwrap();
        std::fs::write(upd39.join(FILE), r#"{"introSeen":["poe2"],"versionNow":"2.1.38","versionBefore":"2.1.37","tourDone":true}"#).unwrap();
        let mut n = Guide::new(Some(&upd39), "2.1.39");
        assert!(n.tour_news_due() && n.tour_due().is_none(), "the hint, not the tour");
        n.tour_news_answer(true);
        assert!(!n.tour_news_due() && n.tour_due() == Some(0), "Ja: the big tour");
        n.tour_skip();
        let n2 = Guide::new(Some(&upd39), "2.1.39");
        assert!(!n2.tour_news_due() && n2.tour_due().is_none(), "never again");
        std::fs::write(upd39.join(FILE), r#"{"versionNow":"2.1.38","tourDone":true}"#).unwrap();
        let mut no = Guide::new(Some(&upd39), "2.1.39");
        no.tour_news_answer(false);
        let no2 = Guide::new(Some(&upd39), "2.1.39");
        assert!(!no2.tour_news_due() && no2.tour_due().is_none(), "Nein: never again");
        let _ = std::fs::remove_dir_all(&upd39);
        // A player from before (no tourDone in the file) sees it once after the update.
        let old: Saved = serde_json::from_str(r#"{"introSeen":["poe2"],"versionNow":"2.1.37"}"#).unwrap();
        assert!(!old.tour_done);
        // An update (settings there, no guide file yet): not asked.
        let upd = std::env::temp_dir().join(format!("loyd-guide-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&upd);
        std::fs::create_dir_all(&upd).unwrap();
        std::fs::write(upd.join("settings.json"), "{}").unwrap();
        // Only the settings file (the app writes it at every start): still a new install.
        assert!(Guide::new(Some(&upd), "2.1.36").setup_due(), "settings alone: new");
        std::fs::remove_file(upd.join(FILE)).unwrap();
        std::fs::write(upd.join("poe2-run.json"), "{}").unwrap();
        assert!(!Guide::new(Some(&upd), "2.1.36").setup_due());
        let _ = std::fs::remove_dir_all(&upd);
        // Every function in the overview has its section.
        let list = Guide::new(None, "2.1.36").features_json("de");
        for f in list["features"].as_array().unwrap() {
            assert!(["campaign", "trade", "endgame", "help", "meter", "extra"].contains(&f["cat"].as_str().unwrap_or("")), "{}", f["id"]);
        }
        g.coach_done();
        assert!(!Guide::new(Some(&dir), "2.1.32").coach_due());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_introduction_shows_everything_and_what_is_coming() {
        let g = Guide::new(None, "2.1.18");
        let poe = g.intro_json("poe2", "de");
        let cards = poe["cards"].as_array().unwrap();
        assert!(cards.len() <= INTRO_MAX && cards.len() >= 5, "short: {}", cards.len());
        assert_eq!(cards[0]["title"], "Was die App macht");
        assert!(cards.iter().any(|c| c["title"] == "🔍 Item-Check mit Preis" && c["choice"] == "filter"), "the item check with price and filter");
        assert!(cards.iter().any(|c| c["choice"] == "look"), "the card's look and Alt-Tab to tap");
        assert!(cards.iter().any(|c| c["title"] == "Wähle deinen Build"), "the build card");
        let aion = g.intro_json("aion2", "en");
        assert!(aion["cards"].as_array().unwrap().iter().any(|c| c["title"] == "F9 shows and hides it"));
        for f in &g.features {
            for l in ["de", "en", "fr"] {
                assert!(f.title.get(l).is_some_and(|t| !t.is_empty()) && f.text.get(l).is_some_and(|t| !t.is_empty()), "{} {l}", f.id);
            }
        }
        for t in &g.tips {
            assert!(g.features.iter().any(|f| f.id == t.feature), "tip {} names a function", t.id);
            for l in ["de", "en", "fr"] {
                assert!(t.text.get(l).is_some_and(|x| !x.is_empty()), "tip {} {l}", t.id);
            }
        }
    }

    #[test]
    fn tips_only_in_town_now_and_then_and_never_for_used_ones() {
        let mut g = Guide::new(None, "2.1.18");
        assert_eq!(g.tip("de", false, 0), None, "not outside town");
        let first = g.tip("de", true, 1_000).expect("a tip in town");
        assert_eq!(g.tip("de", true, 5_000).as_deref(), Some(first.as_str()), "stays a while");
        assert_eq!(g.tip("de", true, 1_000 + TIP_SHOWN_MS + 1), None, "then gone");
        assert_eq!(g.tip("de", true, 1_000 + TIP_SHOWN_MS + 60_000), None, "a long pause");
        for t in g.tips.clone() {
            g.used(&t.feature);
        }
        assert_eq!(g.tip("de", true, 10 * TIP_PAUSE_MS), None, "every function used: no tips");
        let mut h = Guide::new(None, "2.1.18");
        let mut now = 0;
        let mut shown = 0;
        while h.tip("de", true, now).is_some() || now < 100 * TIP_PAUSE_MS {
            if h.tip_now.as_ref().is_some_and(|(_, u)| *u == now + TIP_SHOWN_MS) {
                shown += 1;
            }
            now += TIP_PAUSE_MS / 2;
            if now > 200 * TIP_PAUSE_MS {
                break;
            }
        }
        assert!(shown <= h.tips.len() * TIP_MAX as usize, "each tip at most {TIP_MAX} times");
        assert!(newer("2.1.18", "2.1.17") && !newer("2.1.9", "2.1.17") && newer("2.1.17", ""));
    }
}
