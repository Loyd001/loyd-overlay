//! Game module Path of Exile 2: campaign splits and a death counter for
//! streamers, from the game's `Client.txt` only. No packet capture, no game
//! memory, nothing sent to the game, no automation (GGG's rules for
//! third-party tools).
//!
//! - `tail`: find `Client.txt`, follow it (read only)
//! - `parser`: line → event, templates from `src/data/poe2/patterns.json`
//! - `run`: act, splits, deaths, level; kept on disk
//! - `server`: the page for OBS and the overlay window, on 127.0.0.1
//!
//! Hotkeys (global, they only reach this app), set in Settings → Keybinds,
//! combinations only; default Ctrl+Shift+F9 start/pause, +F10 split, +F11
//! reset (press twice), +F12 show/hide the overlay window (`keys`).
//!
//! Log line shapes were learned from the player's own Client.txt and from the
//! open-source tools ExileCompass and Exile-UI (shapes only, no code).
//! Not affiliated with or endorsed by Grinding Gear Games.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

pub mod areas;
pub mod builds;
pub mod bosses;
pub mod callouts;
// loyd-overlay: 2.1.47 – "Loyd ist jetzt live" and "Antwort von loyd.gg" over the game, only when safe.
pub mod attention;
pub mod glossary;
pub mod hints;
pub mod img;
pub mod price;
pub mod itemback;
pub mod items;
pub mod keys;
pub mod parser;
pub mod route;
pub mod run;
pub mod server;
pub mod share;
pub mod tail;
// Umbau 2, Teil C: Spickzettel, Stoppuhr, the act's end against the best, the XP light.
pub mod tools;
pub mod trade;
pub mod filter;
pub mod data;
pub mod waystone;
pub mod who;
pub mod maps;
pub mod reports;
pub mod endgame;
pub mod craft;
pub mod searches;
pub mod parts;
pub mod panes;
pub mod places;
pub mod sketches;
pub mod baum;
pub mod names;
// 2.1.39: the big tour with arrows over the windows.
pub mod tour;
// 2.1.39: Gemmenschneiden-Hilfe (Ctrl+C over an uncut gem).
pub mod cut;
// 2.1.39: the build as a .build file for the game's Build Planner.
pub mod buildfile;
// 2.4.0: the player's own build (a pasted code or .build file), read, made into one of ours, and kept.
pub mod buildcode;
pub mod ownbuild;
pub mod ownstore;
// 2.2.0: the passive points a character has, from the log.
pub mod passives;
pub mod gems10;
// loyd-overlay: 2.1.47 – does a support fit its skill in 1.0 (game data).
pub mod fits;
// loyd-overlay: 2.1.47 – the loyd.gg page of an item, "?von=app" on every loyd.gg page opened.
pub mod lexikon;
pub mod starthilfe;
// 2.1.50: "Weniger ist mehr" – a new install starts lean, notes one after another.
pub mod keep;
// 2.3.1: ticks 2.3.0 kept by their place, read by the list they were made in – once.
pub mod oldticks;
/// 2.4.0: two builds' ways changed with the tree of 1.0.1 – the progress carried over.
pub mod waymove;
pub mod lean;
// loyd-overlay 2.1.51: „Ausrüstung in 1 Minute einrichten“.
pub mod gearsetup;
// loyd-overlay 2.1.51b: „Kontext statt Menü“ – one small line on the card.
pub mod context;
pub mod support;
// Umbau, Teil C: the Vorführ-Modus (example data for recordings, only in memory).
pub mod demo;
mod wins;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde_json::json;

use parser::Patterns;
use run::{Best, Run};

/// How much of the log written before the overlay started it reads to learn
/// who and where you are.
const HISTORY_BYTES: u64 = 4 * 1024 * 1024;
pub const WINDOW_LABEL: &str = "loyd-poe2";
/// The overlay window's size at scale 1, logical pixels.
/// 2.1.32: 10 px wider for the wide scroll bar (TEST-23), outside the card it lets clicks through.
const WINDOW_SIZE: (f64, f64) = (326.0, 520.0);

pub struct Poe2 {
    pub run: Run,
    pub best: Best,
    pub patterns: Patterns,
    pub log_path: Option<PathBuf>,
    pub game_running: bool,
    /// The overlay window hidden by hotkey (until pressed again).
    pub window_hidden: bool,
    pub port: Option<u16>,
    pub reset_guard: keys::ResetGuard,
    /// The overlay page's clickable places, in its window's pixels.
    pub buttons: Vec<(i32, i32, i32, i32)>,
    pub route: route::Route,
    pub glossary: glossary::Glossary,
    /// Boss tips (bosses.rs).
    pub bosses: bosses::Bosses,
    /// Boss lines → short notes (callouts.rs), and the note showing now
    /// (text, until when).
    pub callouts: callouts::Callouts,
    pub callout: Option<(String, i64)>,
    /// Build-Begleiter (builds.rs): the builds, each character's pick, the
    /// level-up note showing, the picker open on the card.
    pub builds: builds::Builds,
    pub build_fields: builds::Fields,
    pub picks: builds::Picks,
    /// 2.2.0: per character the passive points seen allocated in the log (passives.rs).
    pub passives: passives::Points,
    /// Short notes for the note window, one after the other: text, kind
    /// ("build", "milestone"), from, until.
    pub notes: Vec<(String, &'static str, i64, i64)>,
    /// The build block glows until then (a new point or gem is due).
    pub build_flash: i64,
    /// This play session (since PoE2 started), for the recap.
    pub session: Option<Session>,
    pub build_picker: bool,
    /// 2.1.51: the build picker shows every class („Alle Klassen anzeigen“).
    pub picker_all: bool,
    /// "loyd.gg" or "built-in".
    pub route_source: &'static str,
    pub fields: route::Fields,
    pub progress: route::Progress,
    /// The overlay's size, 0.7–1.6 (buttons on the card).
    pub scale: f64,
    /// The route area you were last in (its route id), for "don't miss".
    last_route_area: Option<String>,
    /// Left an area with a permanent reward not ticked: its name and the
    /// rewards, until dismissed.
    pub miss_warning: Option<serde_json::Value>,
    /// The search box open (button or key).
    pub glossary_open: bool,
    /// The area collector (areas.rs); `collector_dirty`: to write out.
    pub collector: areas::Collector,
    pub collector_dirty: bool,
    /// Splits already told about (an act done shows once).
    pub splits_seen: usize,
    /// The act just done, for a few seconds on the card (and to share).
    pub act_done: Option<(run::ActDone, i64)>,
    /// Window moves the page asks for (drag, resize); set by `start`, so
    /// the window code stays out of what does not need it (tests).
    pub window_op: Option<Arc<dyn Fn(WindowOp) + Send + Sync>>,
    /// Item-Check: the property list, the item shown (card JSON) and a count
    /// that changes with each new item (the window renders on a change).
    pub item_stats: items::Stats,
    pub item: Option<serde_json::Value>,
    pub item_seq: u64,
    /// 2.1.25: hints, the card's look, the race against Loyd, the price.
    pub x: Extra,
    dir: PathBuf,
    dirty: bool,
}

/// What 2.1.25 added to the state (one place for both starts).
#[derive(Default)]
pub struct Extra {
    /// 2.4.0: the player's own builds.
    pub own: ownstore::Shelf,
    /// Umbau 2, Teil C: the stopwatch and the Spickzettel picture shown now.
    pub watch: tools::Watch,
    pub cheat_i: usize,
    /// 2.1.47: the live note and the report answer over the game (attention.rs).
    pub attn: attention::Attention,
    /// 2.1.50: when the last waiting note of a new install's first hour begins (lean.rs).
    pub lean_last: Option<i64>,
    /// The game's language, by the log's lines ("de", "en", "fr").
    pub game_lang: Option<String>,
    /// Rewards told about at an act's end, per character (poe2-told.json).
    pub told: std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    /// The act-end warning on the card: rewards left behind (until dismissed).
    pub missed: Vec<serde_json::Value>,
    pub level_warn: hints::LevelWarn,
    /// 2.1.43: the beginner notes already said (starthilfe.rs), read once from the app's folder.
    pub starthilfe: Option<std::collections::BTreeSet<String>>,
    /// Deaths in the boss area you are in (its id, how many).
    pub boss_deaths: Option<(String, u32)>,
    /// Loyd's act times (loyd.gg): act → (act ms, total ms).
    pub loyd: std::collections::BTreeMap<u32, (i64, i64)>,
    /// 2.1.48: when Loyd's app last sent an act time (ms), for "Rennen läuft!".
    pub loyd_stand: i64,
    /// 2.1.48: the update note shown last: (through the Store, the example).
    pub update_note: Option<(bool, bool)>,
    /// 2.1.49: the price search's lines for the item shown (on/off, minimum – set by the player).
    pub price_filters: Vec<price::Filter>,
    /// The price of the item shown (price.rs) and its trade page.
    pub item_price: Option<serde_json::Value>,
    pub item_item: Option<items::Item>,
    /// 2.3.1: the hint „Item-Check ist aus – einschalten?“ (itemback.rs).
    pub item_off: itemback::Hint,
    /// 2.3.1: the arrangement left overlays out: waits until the overlays are seen, then said until this time.
    pub drop_wait: bool,
    pub drop_until: i64,
    /// 2.1.26 "Das trage ich": the items worn, per character and place
    /// (the game's item class), as copied (poe2-worn.json, in the backup).
    pub worn: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    /// The item shown, counted: a price waited for goes to the same one.
    pub item_no: u64,
    pub price_tries: u32,
    /// The passive tree's window: the page it shows (loyd.gg), counted.
    pub tree_url: Option<String>,
    pub tree_seq: u64,
    /// Kaufanfragen (trade.rs), newest first; only in memory.
    pub trades: Vec<trade::Request>,
    pub trade_no: u64,
    /// 2.1.27: the loot filter's last install ({ok, path | error}).
    pub filter_result: Option<serde_json::Value>,
    /// 2.1.30: log lines not read but looking like they should be, by kind.
    pub unknown_lines: std::collections::BTreeMap<&'static str, u32>,
    /// 2.1.31: the log not found ("missing") or not written while PoE2 runs
    /// ("stale"); a folder was picked (look again now).
    pub log_help: Option<&'static str>,
    pub log_repick: bool,
    /// PoE2 in exclusive full screen (the card cannot show over it).
    pub fullscreen: bool,
    /// The last waystone checked (when, its check): the map tracker notes
    /// its modifiers when a map starts soon after.
    pub waystone_last: Option<(i64, serde_json::Value)>,
    /// Karten-Tracker and the endgame plan (2.1.31).
    pub maps: maps::Tracker,
    pub endgame: endgame::Plan,
    pub endgame_done: std::collections::BTreeMap<String, endgame::Mine>,
    /// "Beispiel zeigen" (Was kann die App?): the card shows made-up maps
    /// and the plan until then (nothing is kept).
    pub example_until: i64,
    /// loyd-overlay: Spieltest o – the main window's preview asks for the example: every overlay's data, also of those off.
    pub example_all: bool,
    /// 2.1.36: steps ticked by the app on entering an area further on (count, when).
    pub auto_tick: Option<(usize, i64)>,
    /// 2.1.35: the numbers of reports sent from here; one loyd.gg answered "erledigt".
    pub reports: Vec<String>,
    pub report_done: Option<(String, String)>,
    /// 2.1.50: that answer's report is marked done in the admin ("Behoben ✅"), not only answered.
    pub report_fixed: bool,
    /// 2.1.50 (NACHTEST 9): the answers seen (×), per number (reports.rs `pick`).
    pub report_seen: std::collections::BTreeMap<String, String>,
    /// 2.1.51: the guided gear setup running now (gearsetup.rs).
    pub gear_setup: Option<gearsetup::Run>,
    /// 2.1.51b: the context line closed with × – its kind, in the visit (area entered at) it was closed.
    pub ctx_closed: Option<(Vec<String>, Option<i64>)>,
    /// 2.1.52a: „Build wählen“ pressed with the Build-Begleiter off – on (the setting may still be on its way).
    pub build_on_now: bool,
    /// 2.1.52: the question „Hattest du vorher …?“ answered in this run (the setting may still be on its way).
    pub back_asked: bool,
    /// 2.3.1: „Deine Builds wurden aktualisiert …“ waits until it can be seen in the game (oldticks.rs).
    pub picks_hint: bool,
    /// 2.1.50: the notes over the game cannot be seen now (PoE2 not the game shown or not in front):
    /// the one-time notes (live, answer, update) wait – never spent unseen.
    pub unseen: bool,
    /// 2.1.32: the time of the log's last line (any line).
    pub log_last: i64,
    /// 2.1.32: the item shown is a made-up example (nothing can be kept as worn).
    pub item_example: bool,
    pub next_is_example: bool,
    /// 2.1.46: the item checked is the worn piece made better with an orb – kept anew (its key).
    pub item_upgraded: Option<String>,
    /// 2.3.2 (report #49): the ring kept last from the item window (its text) and the one whose hand it took – „Doch
    /// rechter Ring?“ brings that one back.
    pub ring_out: Option<(String, String)>,
    /// 2.1.37: names seen joining or leaving your area (party members, never yours).
    pub joined: std::collections::BTreeSet<String>,
    /// 2.3.1: the beginner notes of this session (text, what was remembered as said) – unsaid ones are forgotten again.
    pub told_now: Vec<(String, String)>,
    /// 2.2.0: whose passive lines this session's are (a level up or death of a character in it), and the
    /// lines waiting for it (passives.rs).
    pub pass_owner: Option<String>,
    pub pass_waiting: Vec<(String, bool, String)>,
    /// 2.2.0l: the whole log read back for the character's Ascendancy points (passives.rs `asc_net`): while it runs,
    /// the Ascendancy words seen meanwhile (put on top after); `asc_scanned` – for whom and which Ascendancy it ran.
    pub asc_during: Option<Vec<(String, bool)>>,
    pub asc_scanned: Option<(String, String)>,
    /// 2.1.37b: at the character selection or the login (the log says so): only
    /// the knob shows, until an area is entered.
    pub in_menu: bool,
    /// 2.1.37b: a character picked by hand that the log has not shown playing yet:
    /// its clock waits (never the time of another character on its clock).
    pub unconfirmed: bool,
    /// 2.3.1 (#45): „Wer spielt gerade?“ and „Pausiert – weiter?“ (who.rs).
    pub who: who::Who,
    /// 2.1.37d (TEST-31): the log names no character at the login. After the
    /// character selection the first area tells: one the new character has never
    /// been in (it starts in the Riverbank) is an existing character – the one
    /// played before it. `after_select`: the next area is the first after it.
    pub after_select: bool,
    /// How far in the route each character got (route index), from every area it entered.
    pub furthest: std::collections::BTreeMap<String, usize>,
    /// 2.1.37: your other characters' runs (poe2-runs.json), back when you play them again.
    pub others: std::collections::BTreeMap<String, Run>,
    /// 2.1.37 Baukasten (parts.rs): which parts show as windows, where, how see-through.
    pub layout: parts::Layout,
    /// Each part window's clickable places (its label → rects in its pixels), like `buttons`.
    pub rects: std::collections::BTreeMap<String, Vec<(i32, i32, i32, i32)>>,
    /// 2.1.37b: how tall each part window at its home place may be (logical px) –
    /// down to the game's controls; more content scrolls (parts::relayout).
    pub part_max: std::collections::BTreeMap<String, f64>,
    /// 2.1.37c: how tall each part's content is (before it scrolls), as its page says.
    pub part_need: std::collections::BTreeMap<String, f64>,
    /// Umbau 2: the shown overlays lying over another one (parts::check_overlaps) – a red frame in the edit mode.
    pub overlap: std::collections::BTreeSet<String>,
    /// Spieltest i: where each overlay's core content ends (logical px, its page says it; places::core_height).
    pub part_core: std::collections::BTreeMap<String, f64>,
    /// Spieltest i: the overlays whose page has nothing to show now (their neighbours get the room, places::reflow).
    pub part_empty: std::collections::BTreeSet<String>,
    /// 2.1.37f (the WebView2 memory growth with area changes, UEBERGABE.md): the
    /// overlay pages load anew at an area change (the game's loading screen) once
    /// `RELOAD_EVERY_MS` have passed – the pages see `reloadSeq` grow.
    pub reload_seq: u64,
    pub last_reload: i64,
    /// 2.1.37 Gebietskarte: our own sketches of the areas (sketches.rs).
    pub sketches: sketches::Sketches,
}

/// "Beispiel zeigen": a made-up item for the item window, taken by its
/// watcher (no price asked, stays open without the game).
pub static EXAMPLE_ITEM: Mutex<Option<String>> = Mutex::new(None);

/// 2.1.48: the price key was pressed (when, ms): the item it copies gets its price asked; a copy
/// later than `PRICE_KEY_MS` after it is a plain item check again.
pub static PRICE_NEXT: Mutex<Option<i64>> = Mutex::new(None);
/// 2.3.1: when our own item or price key sent Ctrl+C (its copy is that press's one look at the clipboard).
static COPY_SENT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
/// 2.3.1: the item copied while the item check was off – „Einschalten“ on the hint shows it (nothing read again).
pub static ITEM_AGAIN: Mutex<Option<String>> = Mutex::new(None);
pub const PRICE_KEY_MS: i64 = 3_000;

/// 2.1.35: one weapon set as the item window shows it: main hand, off hand
/// (or both taken by a two-handed weapon; a bow leaves it to its quiver).
fn set_json(mine: Option<&std::collections::BTreeMap<String, String>>, n: u8) -> serde_json::Value {
    let get = |h: &str| mine.and_then(|m| m.get(&format!("set{n}:{h}"))).and_then(|t| items::parse(t));
    let (main, off) = (get("main"), get("off"));
    let hands = main.as_ref().map(items::Item::hands);
    json!({
        "main": main.as_ref().map(|i| i.name.clone()),
        "off": off.as_ref().map(|i| i.name.clone()),
        "both": hands == Some(items::Hands::Two),
        "bow": hands == Some(items::Hands::Bow),
    })
}

/// 2.1.39: a town or hideout by the game's area id ("G1_town" … "G6_town", interludes, hideouts) –
/// also those the route does not know yet (acts 5 and 6). The log gives them a level; it means nothing.
pub fn is_town_id(id: &str) -> bool {
    let l = id.to_ascii_lowercase();
    l.ends_with("_town") || l.contains("_town_") || l.contains("hideout")
}

/// 2.1.39: the test instance's own data folder ("gg.loyd.overlay.test") – never the real app's.
pub fn is_test_dir(dir: &Path) -> bool {
    dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".test"))
}

/// 2.1.39: the last item text, kept in the test instance only.
pub const LAST_ITEM_FILE: &str = "letzter-item-text.txt";

/// 2.1.39: a piece put into its place; a weapon set stays possible as in the game – a
/// two-handed weapon takes both hands (a bow keeps its quiver), something in the off
/// hand frees the hand of a two-hander (a quiver stays with a bow).
/// 2.3.1 (#46): a sceptre beside a wand is held in the off hand, whichever was kept first; true when the two hands were
/// swapped for it.
pub fn wear_into(m: &mut std::collections::BTreeMap<String, String>, key: &str, text: String) -> bool {
    if let Some((set, hand)) = key.split_once(':').filter(|(s, _)| s.starts_with("set")) {
        let other = format!("{set}:{}", if hand == "main" { "off" } else { "main" });
        let new = items::parse(&text);
        let old = m.get(&other).and_then(|t| items::parse(t));
        let clash = match (hand, new.as_ref(), old.as_ref()) {
            ("main", Some(n), Some(o)) => items::clash(n, o),
            ("off", Some(n), Some(o)) => items::clash(o, n),
            _ => false,
        };
        if clash {
            m.remove(&other);
        }
    }
    m.insert(key.to_string(), text);
    if let Some((set, _)) = key.split_once(':').filter(|(s, _)| s.starts_with("set")) {
        let (main, off) = (format!("{set}:main"), format!("{set}:off"));
        let kind = |k: &str| m.get(k).and_then(|t| items::parse(t)).and_then(|i| i.weapon_kind());
        if kind(&main) == Some("sceptre") && kind(&off) == Some("wand") {
            if let (Some(a), Some(b)) = (m.remove(&main), m.remove(&off)) {
                m.insert(main, b);
                m.insert(off, a);
                return true;
            }
        }
    }
    false
}

/// 2.1.35: weapon-set pieces kept by their class before ("zauberstäbe#1")
/// move to their set's hand ("set1:main"); true when something moved.
pub fn migrate_worn(worn: &mut std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>) -> bool {
    let mut moved = false;
    for m in worn.values_mut() {
        let old: Vec<(String, String)> = m.iter().filter(|(k, _)| k.contains('#')).map(|(k, v)| (k.clone(), v.clone())).collect();
        for (k, text) in old {
            let Some(it) = items::parse(&text).filter(|i| i.twice() == Some(items::Twice::Set)) else { continue };
            let n = k.rsplit('#').next().and_then(|n| n.parse::<u8>().ok()).unwrap_or(1);
            m.remove(&k);
            m.entry(it.slot_key(n)).or_insert(text);
            moved = true;
        }
    }
    moved
}

impl Extra {
    fn load(dir: &Path) -> Self {
        let mut worn = read_json(&dir.join(WORN));
        if migrate_worn(&mut worn) {
            let _ = crate::atomic_file::write(&dir.join(WORN), serde_json::to_string_pretty(&worn).unwrap_or_default().as_bytes());
        }
        Extra {
            told: read_json(&dir.join(TOLD)),
            own: ownstore::Shelf::load(dir),
            worn,
            maps: maps::Tracker::load(dir),
            endgame: endgame::Plan::load(dir),
            endgame_done: endgame::load_done(dir),
            reports: reports::load(dir),
            report_seen: reports::load_seen(dir),
            others: read_json(&dir.join(OTHERS)),
            layout: {
                let mut l = parts::Layout::load(dir, dir.join("poe2-run.json").exists());
                // Umbau: the one card becomes single overlays once – the same boxes on.
                let off: Vec<&str> = CARD_PARTS.iter().copied().filter(|p| setting(dir, &format!("loyd.poe2.card.{p}")).as_deref() == Some("false")).collect();
                let opacity = setting(dir, "loyd.poe2.cardOpacity").and_then(|v| v.parse::<f64>().ok()).map(|v| if v <= 1.0 { v * 100.0 } else { v }).map(|v| v.round().clamp(40.0, 100.0) as u8);
                if parts::from_card_with(&mut l, &off, opacity) {
                    l.save(dir);
                    crate::loyd::diag::line("parts: the card became single overlays");
                }
                l
            },
            sketches: sketches::Sketches::load(dir),
            ..Default::default()
        }
    }
}

const TOLD: &str = "poe2-told.json";
/// 2.1.37: the runs of your characters not played now.
const OTHERS: &str = "poe2-runs.json";
pub const WORN: &str = "poe2-worn.json";

/// The card's look (Settings → Karte anpassen): 2.1.36 "simple" (Einfach)
/// or "pro" (Profi), before "compact", "normal", "all"; each part on or off;
/// how see-through (40–100 %).
pub const CARD_MODE_KEY: &str = "loyd.poe2.cardMode";
pub const CARD_MODES: [&str; 2] = ["simple", "pro"];

/// 2.1.36: the look as it is now. The old ones map over: "compact" →
/// Einfach, "normal" and "all" → Profi (what the card showed them). Not set:
/// a player from before (a run kept) saw "normal" – Profi; a new install
/// starts with Einfach.
pub fn card_mode_from(stored: Option<&str>, played_before: bool) -> &'static str {
    match stored {
        Some("simple" | "compact") => "simple",
        Some("pro" | "normal" | "all") => "pro",
        _ if played_before => "pro",
        _ => "simple",
    }
}

/// 2.1.36: folds kept per old look ("normal:build") moved to Profi
/// ("pro:build"); "normal" wins over "all", Kompakt's are dropped. None when
/// there was nothing old.
pub fn fold_moved(fold: &str) -> Option<String> {
    let m: serde_json::Map<String, serde_json::Value> = serde_json::from_str(fold).ok()?;
    if !m.keys().any(|k| k.starts_with("normal:") || k.starts_with("all:") || k.starts_with("compact:")) {
        return None;
    }
    let mut out = serde_json::Map::new();
    for prefix in ["all:", "normal:"] {
        for (k, v) in m.iter().filter(|(k, _)| k.starts_with(prefix)) {
            out.insert(format!("pro:{}", &k[prefix.len()..]), v.clone());
        }
    }
    for (k, v) in m.iter().filter(|(k, _)| k.starts_with("pro:") || k.starts_with("simple:")) {
        out.insert(k.clone(), v.clone());
    }
    Some(serde_json::Value::Object(out).to_string())
}

/// Once at the start: the look and its folds in the 2.1.36 words.
fn migrate_card_look(dir: &Path) {
    let stored = setting(dir, CARD_MODE_KEY);
    let now = card_mode_from(stored.as_deref(), dir.join("poe2-run.json").exists());
    if stored.as_deref() != Some(now) {
        crate::loyd::diag::line(&format!("poe2 card look: {} -> {now}", stored.as_deref().unwrap_or("(none)")));
        set_setting(CARD_MODE_KEY, now);
    }
    if let Some(f) = setting(dir, CARD_FOLD_KEY).and_then(|f| fold_moved(&f)) {
        set_setting(CARD_FOLD_KEY, &f);
    }
}

/// 2.1.36: the language from the card or the first start, as Settings sets it
/// (the meter, the tray and the plugins follow).
pub fn set_language(lang: &str) {
    if !["de", "en", "fr"].contains(&lang) {
        return;
    }
    set_setting("dpsMeter.language", lang);
    if cfg!(test) {
        return;
    }
    let Some(app) = APP.get() else { return };
    crate::loyd::tray::relabel(app);
}
/// 2.1.32: "keys", the key bar at the card's foot ("F7 Karte · …").
pub const CARD_PARTS: [&str; 7] = ["route", "boss", "build", "times", "buttons", "tips", "keys"];
pub const CARD_OPACITY_KEY: &str = "loyd.poe2.cardOpacity";
/// Which parts are folded, per look ({"normal:build": true, …}); 2.1.27,
/// before only in the page's own storage (lost when its origin changed).
pub const CARD_FOLD_KEY: &str = "loyd.poe2.cardFold";
/// The tip about folding, shown once (on until "false").
pub const FOLD_TIP_KEY: &str = "loyd.poe2.foldTip";
/// 2.1.40: "🎁 Twitch Drops aktiv" closed (×) on this day ("2026-12-12"): back the next day.
pub const DROPS_KEY: &str = "loyd.poe2.dropsHidden";
/// 2.1.40: the one-time note about the new league (start page and card) was shown/closed.
pub const LEAGUE_NOTE_KEY: &str = "loyd.leagueNote";

/// 2.1.40: the day in the computer's time ("2026-12-12"), for "back the next day".
pub fn local_day(now: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_millis_opt(now).single().map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

/// 2.1.40: the new league's one-time note (GGG's 1.0.0 patch notes: Varric, supply caches).
pub fn league_note(lang: &str) -> &'static str {
    match lang {
        "en" => "🏰 New league: Conquerors of Wraeclast – collect the supply caches in each area and bring them to Varric to build your army.",
        "fr" => "🏰 Nouvelle ligue : Conquerors of Wraeclast – récupère les réserves dans chaque zone et rapporte-les à Varric pour bâtir ton armée.",
        _ => "🏰 Neue Liga: Conquerors of Wraeclast – sammle in jedem Gebiet die Vorräte und bring sie zu Varric, um deine Armee aufzubauen.",
    }
}

/// A fold map as the page sends it: "<look>:<part>" → true/false, small.
pub fn fold_ok(v: &str) -> bool {
    v.len() <= 2_000
        && serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(v).is_ok_and(|m| {
            m.len() <= 60 && m.iter().all(|(k, x)| x.is_boolean() && k.len() <= 40 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == ':' || c == '-'))
        })
}
/// The card only while PoE2 is in front (on unless "false").
pub const FRONT_KEY: &str = "loyd.poe2.onlyInFront";
/// 2.1.47: at most this many notes wait behind the one showing (push_note).
pub const NOTES_WAITING: usize = 3;

/// 2.1.52: „Dein Build „…“ ist wieder da“ – an old build back (NACHFOLGER-RUECKNAHME.md).
fn back_note(b: &builds::Build, lang: &str) -> String {
    let title = b.title.get(lang).unwrap_or(b.slug.as_str());
    match lang {
        "en" => format!("✨ Your build „{title}“ is back."),
        "fr" => format!("✨ Ton build « {title} » est de retour."),
        _ => format!("✨ Dein Build „{title}“ ist wieder da."),
    }
}

/// 2.1.51c: an act whose lowest area level is more than this above the character's level is not its own (`fix_act`).
pub const ACT_LEVEL_MARGIN: u32 = 12;

/// 2.1.47 (a player: "Spiel läuft mit der App total schwammig und ruckelig"): Leistungsmodus – no animations,
/// the windows ask and draw less often. Off unless "true".
pub const PERF_KEY: &str = "loyd.poe2.perf";

/// The app (set at the start), to write settings from the module.
static APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

/// Write a setting as the settings page does (and tell the pages).
pub fn set_setting(key: &str, value: &str) {
    // Tests write no settings.
    if cfg!(test) {
        return;
    }
    use tauri::{Emitter, Manager};
    let Some(app) = APP.get() else { return };
    if let Some(state) = app.try_state::<crate::app::AppState>() {
        state.settings.set(key, value);
    }
    let _ = app.emit("setting-changed", json!({ "key": key, "value": value }));
}

impl Poe2 {
    #[cfg(test)]
    pub fn for_test() -> Self {
        // Tests never write into the player's folder: a folder of their own.
        fn test_dir() -> PathBuf {
            let d = std::env::temp_dir().join(format!("loyd-poe2-test-{}", std::process::id()));
            let _ = std::fs::create_dir_all(&d);
            d
        }
        Self {
            run: Run::default(),
            best: Best::default(),
            patterns: Patterns::default_set(),
            log_path: None,
            game_running: false,
            window_hidden: false,
            port: None,
            reset_guard: keys::ResetGuard::default(),
            buttons: Vec::new(),
            route: route::Route::default(),
            glossary: glossary::Glossary::default(),
            bosses: bosses::Bosses::default(),
            callouts: callouts::Callouts::default(),
            builds: builds::Builds::default(),
            build_fields: serde_json::from_str(builds::BUILT_IN_FIELDS).expect("build fields"),
            picks: builds::Picks::default(),
            passives: passives::Points::default(),
            notes: Vec::new(),
            build_flash: 0,
            session: None,
            build_picker: false,
            picker_all: false,
            callout: None,
            item_stats: items::Stats::default(),
            item: None,
            item_seq: 0,
            x: Extra::default(),
            route_source: "built-in",
            fields: route::Fields::load(&test_dir()),
            progress: route::Progress::default(),
            scale: 1.0,
            last_route_area: None,
            miss_warning: None,
            glossary_open: false,
            collector: Default::default(),
            collector_dirty: false,
            splits_seen: 0,
            act_done: None,
            window_op: None,
            dir: test_dir(),
            dirty: false,
        }
    }

    pub fn dir_path(&self) -> &Path {
        &self.dir
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// What the page shows.
    pub fn state_json(&self, now: i64) -> serde_json::Value {
        let act_done = self
            .act_done
            .as_ref()
            .filter(|(_, at)| now - at < ACT_DONE_SHOWN_MS && self.best_times_on())
            .map(|(d, _)| json!(d));
        let count = self.progress.count(self.run.character.as_deref().unwrap_or(""), &self.route);
        let mut v = json!({
            "lang": language(&self.dir),
            // A tip now and then (only in town), NEU on buttons, an update
            // waiting to be installed (guide.rs, update.rs).
            "tip": self.tip_now(now),
            "marks": crate::loyd::guide::with(|g| g.marks()).unwrap_or_default(),
            "updateReady": crate::loyd::update::ready(),
            "run": self.run,
            "elapsed": self.run.elapsed(now),
            "running": self.run.running(),
            "best": self.best.splits,
            "logFound": self.log_path.is_some(),
            "gameRunning": self.game_running,
            "resetArmed": self.reset_guard.armed(now),
            "area": self.area_json(),
            "build": self.build_json(&language(&self.dir)),
            "sound": self.sound_json(),
            "hasRecap": self.session.is_some() || !recaps(&self.dir).is_empty(),
            "route": { "version": self.route.version, "source": self.route_source, "areas": self.route.areas.len() },
            // "x of y": the route's steps and rewards as `Counting` says.
            "count": { "done": count.0, "total": count.1 },
            // Per act, done and total (the picture's bar over the acts).
            "actProgress": self.route.counted_by_act().into_iter().map(|(act, ids)| {
                let who = self.run.character.as_deref().unwrap_or("");
                json!({ "act": act, "done": ids.iter().filter(|id| self.progress.done(who, id)).count(), "total": ids.len() })
            }).collect::<Vec<_>>(),
            // Where in the act you are (TEST-7: the bar was empty at the end
            // of act 1 with nothing ticked).
            "actPosition": self.act_position().map(|(act, share)| json!({ "act": act, "share": share })),
            "bestTimes": self.best_times_on(),
            "actDone": act_done,
            "actNow": self.act_now_json(now),
            "lastActDone": self.act_done.as_ref().map(|(d, _)| json!(d)),
            // For the progress picture: nothing to miss left behind so far.
            "missedSoFar": self.missed_so_far(),
            "scale": self.scale,
            "missWarning": self.miss_warning,
            "glossaryOpen": self.glossary_open,
            "glossaryTerms": self.glossary.terms.len(),
            "card": self.card_json(),
            "missed": self.x.missed,
            "loyd": self.loyd_json(),
            // 2.1.27: Loyd live (a line on top; "Rennen läuft!" with the race on).
            "live": crate::loyd::live::status(&self.dir, now),
            "raceOn": self.on(hints::RACE_KEY) && !crate::loyd::remote::off("rennen"),
            // "Ich finde die Log-Datei von PoE2 nicht" (2.1.31), full screen.
            "logHelp": self.x.log_help,
            // Endgame (2.1.31): the map now, today, the last ones; the plan.
            "maps": if now < self.x.example_until { self.maps_example(now) } else { self.x.maps.json(self.run.character.as_deref().unwrap_or(""), maps::day_start(now), now) },
            "endgame": if now < self.x.example_until { self.endgame_example() } else { self.endgame_json() },
            "fullscreen": self.x.fullscreen,
            // loyd.gg's emergency switch: a note, "Bitte aktualisieren" (remote.rs).
            "remote": crate::loyd::remote::json(&language(&self.dir), env!("CARGO_PKG_VERSION"), now),
            // "🧹 Loot-Filter noch nicht ausgewählt ▸" until "Erledigt ✓" (or × for good).
            // 2.1.51b: not before the first start's questions and hints are behind.
            "filterTodo": filter::line_due(filter::installed(), setting(&self.dir, filter::DONE_KEY).as_deref() == Some("true"), self.on(filter::LINE_KEY), setup_open()),
            // The one-time tip "Klick auf eine Zeile …" (2.1.28).
            "foldTip": self.on(FOLD_TIP_KEY),
            "keys": keys::labels(&self.dir).into_iter().map(|(a, l)| (a.key().trim_start_matches("loyd.poe2.key.").to_string(), l)).collect::<std::collections::BTreeMap<_, _>>(),
        });
        // 2.1.40 (PoE2 1.0): the note at the build's way and "Im Spiel anzeigen" (remote.rs);
        // "🎁 Twitch Drops aktiv" (from the launch to 26.12.; × hides it for the day). Apart: json!'s limit.
        v["buildNote"] = json!(crate::loyd::remote::build_note(now));
        // 2.1.48: "Rennen läuft!" only in a real race (Loyd live, his act time of the last 3 hours).
        v["raceLive"] = json!(v["raceOn"] == true && hints::race_live(v["live"]["live"] == true && v["live"]["test"] != true, self.x.loyd_stand, now));
        // 2.1.50: lean "Einfach" (one line in "Was jetzt?"); "Mehr Funktionen? → Funktionen" once.
        v["lean"] = json!(self.x.layout.is_lean());
        v["moreHint"] = json!(lean::more_due(self.x.layout.is_lean(), setting(&self.dir, lean::MORE_KEY).as_deref() == Some("true"), setting(&self.dir, lean::FIRST_KEY).and_then(|v| v.parse().ok()), self.x.item_no.min(99) as u32, now));
        v["drops"] = json!(crate::loyd::remote::drops_on(now) && setting(&self.dir, DROPS_KEY).as_deref() != Some(local_day(now).as_str()));
        // 2.1.32 (apart: json! has a limit): in the endgame (a first map
        // done) no campaign parts; "Erster Start in 20 Sekunden" and
        // "🆕 X neue Funktionen" (guide.rs).
        // 2.1.37: your characters (to switch by hand) and whether the one
        // playing has no name yet (a new character before its first level up).
        v["chars"] = json!(self.own_characters());
        // 2.1.37 Baukasten: the layout, and the worn items for the "Ausrüstung" window.
        v["layout"] = self.x.layout.json();
        // Umbau 2, Teil C: the XP light (both levels from Client.txt), the stopwatch, the Spickzettel's pictures.
        v["xpbar"] = tools::xp_json(self.run.level, Some(self.run.area_level).filter(|_| self.run.area_id.is_some()), self.run.area_id.as_deref().is_some_and(is_town_id));
        v["watch"] = self.x.watch.json(now);
        let pics = tools::list(&self.dir);
        v["cheat"] = json!({ "files": pics, "i": self.x.cheat_i.min(pics.len().saturating_sub(1)) });
        v["partMax"] = json!(self.x.part_max);
        v["overlap"] = json!(self.x.overlap);
        // Spieltest i (Loyd: „jedes sichtbare Overlay zeigt seinen Kerninhalt vollständig“): the shown ones whose core does
        // not fit their window – none, when all is well.
        let cut: Vec<&String> = self.x.part_core.iter().filter(|(p, c)| **c > 0.0 && !self.x.part_empty.contains(*p) && parts::shown_labels().contains(&parts::label(p)) && self.x.part_max.get(*p).is_some_and(|m| **c > m + 2.0)).map(|(p, _)| p).collect();
        v["cut"] = json!(cut);
        if self.x.example_all || self.x.layout.windows() && self.x.layout.is_on("map") {
            v["areaMap"] = self.area_map_json();
        }
        if self.x.example_all || self.x.layout.windows() && self.x.layout.is_on("gear") {
            let mine = self.x.worn.get(self.run.character.as_deref().unwrap_or(""));
            v["gear"] = json!(mine.map(|m| m.iter().filter_map(|(k, text)| {
                let it = items::parse(text)?;
                Some(json!({ "key": k, "class": it.class, "name": it.name }))
            }).collect::<Vec<_>>()).unwrap_or_default());
        }
        v["unnamed"] = json!(self.run.character.is_none() && self.log_path.is_some());
        // 2.1.37b: the clock waits for the character picked by hand; at the character selection.
        v["waiting"] = json!(self.x.unconfirmed && self.run.paused_at.is_none());
        // 2.3.1 (#45): the log leaves open who plays – the name says so.
        v["whoAsk"] = json!(self.x.who.ask && !demo::on());
        v["inMenu"] = json!(self.x.in_menu);
        // 2.1.37f: which windows show (a hidden one neither asks nor draws) and the reload.
        v["reloadSeq"] = json!(self.x.reload_seq);
        v["partsShown"] = json!(parts::shown_labels().iter().filter_map(|l| parts::part_of(l)).collect::<Vec<_>>());
        // loyd-overlay: Spieltest p – for the main window's preview: what shows in the game (also while the main window
        // in front hides the overlays).
        // loyd-overlay: Spieltest s – „Bei offenen Spielfenstern ausblenden“ on: the key bar names Ctrl.
        v["paneHide"] = json!(panes::on());
        v["partsLive"] = LIVE_PARTS.lock().clone().map_or_else(|| v["partsShown"].clone(), |l| json!(l));
        // loyd-overlay: Spieltest o – the overlays that have nothing to show now (the main window's preview shows an example).
        v["partsEmpty"] = json!(self.x.part_empty);
        v["cardShown"] = json!(!self.x.layout.windows() && !self.x.layout.collapsed);
        // 2.1.37c: the short preview after the first start's questions (its note, "Alles klar").
        v["preview"] = json!(crate::loyd::games::preview_on());
        v["endgameNow"] = json!(self.x.maps.any(self.run.character.as_deref().unwrap_or("")));
        // 2.1.38: the tour (4 steps) in the quest window – or the mini infos, or the one card;
        // the old boxes of the card only when the tour is done.
        let tour = crate::loyd::guide::with(|g| g.tour_due()).flatten();
        let tour_at = if !self.x.layout.windows() { "card" } else if self.x.layout.is_on("quest") && self.part_relevant("quest") { "quest" } else { "info" };
        // 2.1.39: the tour is its own big window now (tour.rs), not a box in the quest window.
        let _ = tour_at;
        v["tour"] = serde_json::Value::Null;
        v["coach"] = json!(tour.is_none() && crate::loyd::guide::with(|g| g.coach_due()).unwrap_or(false));
        // 2.1.39: „Neu: Tour ansehen?“ once for a player who saw 2.1.38's small tour.
        v["tourNews"] = json!(tour.is_none() && crate::loyd::guide::with(|g| g.tour_news_due()).unwrap_or(false));
        // 2.1.39 (Loyd: "niemand findet das"): the big golden card for "Im Spiel anzeigen" until used or declined.
        v["bfNews"] = json!(crate::loyd::guide::with(|g| !g.was_used("buildFile") && !g.was_used("buildFileNo")).unwrap_or(false));
        v["updateLong"] = json!(crate::loyd::update::ready_long());
        v["perf"] = json!(setting(&self.dir, PERF_KEY).as_deref() == Some("true"));
        v["liveNote"] = json!(setting(&self.dir, attention::LIVE_NOTE_KEY).filter(|m| attention::LIVE_MODES.contains(&m.as_str())).unwrap_or_else(|| "gross".into()));
        // 2.1.47: the build is in the game's planner (its bright way) – the free-point note says so.
        v["bfUsed"] = json!(crate::loyd::guide::with(|g| g.was_used("buildFile")).unwrap_or(false));
        v["newStrip"] = crate::loyd::guide::with(|g| g.strip("poe2")).unwrap_or(serde_json::Value::Null);
        // 2.1.34: "❓ Anleitung" on the card (on unless "false").
        v["guideBtn"] = json!(self.on(GUIDE_BTN_KEY));
        // 2.1.35: "✅ Deine Meldung wurde behoben: <antwort>".
        v["reportDone"] = json!(self.x.report_done.as_ref().map(|(_, a)| a));
        v["reportFixed"] = json!(self.x.report_fixed);
        // 2.1.51: the gear setup on the card (a place at a time), and its offer once after the first start.
        // 2.1.51b: any order; „✓ eingerichtet“ goes after DONE_SHOWN_MS.
        v["gearSetup"] = self.x.gear_setup.as_ref().filter(|r| r.active(now) || r.done_at.is_some_and(|d| now - d < gearsetup::DONE_SHOWN_MS)).map(|r| r.json(now)).unwrap_or(serde_json::Value::Null);
        v["gearOffer"] = json!(gearsetup::offer_due(setting(&self.dir, gearsetup::ASKED_KEY).as_deref() == Some("true"), setup_open(), true, self.gear_kept(), self.x.gear_setup.as_ref().is_some_and(|r| r.active(now))));
        // 2.1.36: steps the app just ticked by itself (shown about 3 seconds).
        v["autoTick"] = json!(self.x.auto_tick.filter(|(_, at)| now - at < 3_500).map(|(n, _)| n));
        // 2.1.51b: the one context line (context.rs) – nothing while the first start or the gear setup runs.
        v["context"] = if setup_open() || v["gearSetup"].is_object() || v["gearOffer"] == true { serde_json::Value::Null } else { context::pick(&self.context_facts(&v, now)).unwrap_or_default() };
        v["gearKept"] = json!(self.gear_kept());
        // 2.1.53: „❤️ Loyd unterstützen“ after a success, in town (support.rs) – then it is the one context line
        // (a success moment is short, twice a day at most).
        // 2.1.53 (TEST-53: it never came – one piece kept, so „Ausrüstung einrichten?“ was due and hid it): in its
        // short moment it goes before the gear offer and the context line.
        let quiet = setup_open() || v["gearSetup"].is_object();
        v["support"] = if quiet { serde_json::Value::Null } else { self.support_due(now).map_or(serde_json::Value::Null, |n| json!(n)) };
        if v["support"].is_number() {
            v["context"] = serde_json::Value::Null;
            v["gearOffer"] = json!(false);
        }
        // 2.1.52: a build loyd.gg restored – asked once (NACHFOLGER-RUECKNAHME.md).
        v["buildBack"] = if setup_open() { serde_json::Value::Null } else { self.build_back_question().unwrap_or_default() };
        v
    }

    /// 2.1.51b: what the context line looks at (context.rs `Facts`).
    fn context_facts(&self, v: &serde_json::Value, now: i64) -> context::Facts {
        let lang = language(&self.dir);
        let who = self.run.character.clone().unwrap_or_default();
        let area = self.run.area_id.as_deref();
        let calm = self.game_running && area.is_some_and(is_town_id);
        // The first reward left behind before this area, with the tally of its kind.
        let at = self.route.find(area, self.run.area_name.as_deref()).and_then(|h| self.route.areas.iter().position(|a| a.id == h.id));
        let reward = at.and_then(|at| {
            route::tally(&self.route, &self.progress, &who, at).into_iter().find(|t| !t.open.is_empty()).map(|t| {
                let (i, r) = t.open[0];
                let a = &self.route.areas[i];
                json!({ "kind": t.kind, "got": t.got, "total": t.total, "open": t.open.len(), "id": r.id, "text": r.text.get(&lang).unwrap_or(""), "area": a.name.get(&lang).unwrap_or(&a.id) })
            })
        });
        let gem = v["build"]["gem"].as_object().filter(|g| g.get("from").and_then(serde_json::Value::as_u64).is_some_and(|f| f as u32 <= self.run.level)).and_then(|g| g.get("text")).and_then(serde_json::Value::as_str).map(str::to_string);
        let fresh = self.run.area_at.is_some_and(|t| (0..context::BOSS_MS).contains(&(now - t)));
        let boss = v["area"]["nextBoss"]["bosses"][0]["name"].as_str().filter(|_| fresh).map(str::to_string);
        context::Facts {
            calm,
            lean: self.x.layout.is_lean(),
            gear_empty: self.gear_kept() == 0,
            reward,
            gem,
            vendor: Some(self.vendor_line()),
            boss,
            off: context::KINDS.iter().filter(|k| setting(&self.dir, &format!("{}{k}", context::OFF_PREFIX)).as_deref() == Some("true")).map(|k| k.to_string()).collect(),
            closed: self.x.ctx_closed.as_ref().filter(|(_, at)| *at == self.run.area_at).map(|(k, _)| k.clone()).unwrap_or_default(),
        }
    }

    /// 2.1.51b: a press on the context line: "close" (×, this visit), "never" (this kind for good), "got"
    /// (the reward is there: ticked).
    pub fn context_do(&mut self, op: &str, kind: &str, id: &str) {
        if !context::KINDS.contains(&kind) {
            return;
        }
        match op {
            // 2.1.51c (TEST-51b): every kind closed in this visit stays closed until the next area.
            "close" => {
                let at = self.run.area_at;
                let mut kinds = self.x.ctx_closed.take().filter(|(_, a)| *a == at).map(|(k, _)| k).unwrap_or_default();
                kinds.push(kind.to_string());
                self.x.ctx_closed = Some((kinds, at));
            }
            "never" => set_setting(&format!("{}{kind}", context::OFF_PREFIX), "true"),
            "got" if !id.is_empty() => {
                let who = self.run.character.clone().unwrap_or_default();
                self.progress.set(&who, id, true);
                self.save_progress();
            }
            _ => return,
        }
        self.changed();
    }

    /// The current area as the route has it: name, steps (ticked or not),
    /// rewards, where next, boss tips; in the app's language.
    /// "Jetzt ausweichen" on (Settings → Spiele & Verbindung).
    fn callouts_on(&self) -> bool {
        setting(&self.dir, CALLOUTS_KEY).as_deref() != Some("false")
    }

    /// What a boss said: its note, when the list has one.
    pub fn note_callout(&mut self, who: &str, what: &str, now: i64) {
        if !self.callouts_on() {
            return;
        }
        if let Some((text, ms)) = self.callouts.check(who, what, &language(&self.dir)) {
            self.callout = Some((text, now + ms));
        }
    }

    /// Item-Check on (Settings → Spiele & Verbindung)?
    pub fn item_check_on(&self) -> bool {
        // 2.1.37: the item window switched off in the knob's menu: no item check at all.
        setting(&self.dir, items::KEY).as_deref() != Some("false") && !crate::loyd::remote::off("itemcheck") && self.x.layout.is_on(parts::ITEM)
    }

    /// 2.3.1: switched on by the player (the chip, a set, the hint): the layout's switch and the one in the settings –
    /// before, the chip could say „on“ while the settings kept it off.
    pub fn item_check_enable(&mut self) {
        self.x.layout.set_on(parts::ITEM, true);
        if setting(&self.dir, items::KEY).as_deref() == Some("false") {
            set_setting(items::KEY, "true");
        }
        let dir = self.dir.clone();
        self.x.layout.save(&dir);
        self.x.item_off.close();
    }

    /// 2.3.1: an answer on the hint „Item-Check ist aus – einschalten?“: "now" (on, and the item copied shows at once),
    /// "never" („Nicht mehr zeigen“), else only closed (×).
    pub fn item_off_do(&mut self, op: &str) {
        let text = self.x.item_off.close();
        match op {
            "now" => {
                self.item_check_enable();
                *ITEM_AGAIN.lock() = text;
            }
            "never" => set_setting(itemback::HINT_KEY, "false"),
            _ => {}
        }
        self.changed();
    }

    /// 2.1.48: what the item window says about the price before anything is asked: the button
    /// ("ask"), why there is none, a pause by loyd.gg – or nothing (the price check off).
    pub fn price_offer(&self) -> Option<serde_json::Value> {
        if setting(&self.dir, price::KEY).as_deref() == Some("false") {
            return None;
        }
        if crate::loyd::remote::off("preischeck") {
            return Some(json!({ "state": "none", "why": "paused" }));
        }
        let item = self.x.item_item.as_ref()?;
        if self.x.item_example {
            return None;
        }
        Some(match price::query_for(item, &|l| self.item_stats.weight(l)) {
            Ok(_) => json!({ "state": "ask" }),
            Err(why) => json!({ "state": "none", "why": why }),
        })
    }

    /// 2.1.54 (A4): „Runen mitzählen“ in the item window – the comparison anew, at once.
    pub fn set_runes(&mut self, on: bool) {
        set_setting(items::RUNES_KEY, if on { "true" } else { "false" });
        items::set_runes_count(on);
        self.item = self.item_card();
        self.item_seq += 1;
    }

    /// 2.1.49: a press on a search line in the item window (`i`: its number; "on", "min-", "min+",
    /// "max"). Nothing is asked; a price shown for the old lines gives way to the button.
    pub fn price_filter(&mut self, i: usize, op: &str) {
        let Some(f) = self.x.price_filters.get_mut(i) else { return };
        f.change(op);
        if !self.x.item_price.as_ref().is_some_and(|p| p["state"] == "loading" || p["state"] == "wait" || p["state"] == "none") {
            self.x.item_price = Some(json!({ "state": "ask" }));
        }
        self.item_seq += 1;
    }

    /// A text copied while PoE2 is in front: an item? Then it is shown.
    /// Anything else is not looked at further, nothing is kept.
    pub fn note_clipboard(&mut self, text: &str) -> bool {
        self.note_copy(text, true)
    }

    /// 2.3.1 (Loyd: „Ausrüstung immer lesen“): the copy of one key press. With the item check off (`on` false) the own
    /// gear is still kept (the gear setup, a worn piece made better) – no window, but the hint that it is off.
    pub fn note_copy(&mut self, text: &str, on: bool) -> bool {
        let Some(item) = items::parse(text) else { return false };
        // 2.1.51: the gear setup asks for a place – this copy is that place's piece (no item window).
        let now = crate::clock::now_ms();
        if self.x.gear_setup.as_ref().is_some_and(|r| r.active(now)) {
            self.gear_setup_take(item, now);
            return false;
        }
        self.x.item_example = std::mem::take(&mut self.x.next_is_example);
        // 2.1.39 (TEST-37): only in the test instance the last item text is kept, so Loyd can send
        // the game's real wording (letzter-item-text.txt in the test's own data folder; nothing else).
        if is_test_dir(&self.dir) && !self.x.item_example {
            let _ = crate::atomic_file::write(&self.dir.join(LAST_ITEM_FILE), text.as_bytes());
        }
        // 2.1.46 (Loyd live): the worn piece after an orb (a new name, more lines) is still the worn
        // one – kept anew in its place, said in the window ("wurde aufgewertet, gespeichert").
        self.x.item_upgraded = None;
        if !self.x.item_example && item.wearable() {
            let who = self.run.character.clone().unwrap_or_default();
            let key = self.x.worn.get(&who).and_then(|m| m.iter().find(|(_, t)| items::parse(t).is_some_and(|w| items::upgraded_from(&item, &w))).map(|(k, _)| k.clone()));
            if let Some(k) = key {
                if let Some(m) = self.x.worn.get_mut(&who) {
                    m.insert(k.clone(), item.text.clone());
                }
                let _ = crate::atomic_file::write(&self.file(WORN), serde_json::to_string_pretty(&self.x.worn).unwrap_or_default().as_bytes());
                self.x.item_upgraded = Some(k);
            }
        }
        if !on {
            // Switched off by loyd.gg (remote): nothing to switch on here.
            let wanted = setting(&self.dir, itemback::HINT_KEY).as_deref() != Some("false") && !crate::loyd::remote::off("itemcheck") && !demo::on();
            self.x.item_upgraded = None;
            self.x.item_off.copied(text, now, wanted);
            return false;
        }
        self.x.item_item = Some(item);
        self.x.item_no += 1;
        self.x.price_tries = 0;
        self.item = self.item_card();
        self.x.item_price = None;
        self.item_seq += 1;
        crate::loyd::guide::with(|g| g.used("itemCheck"));
        if let Some(w) = self.item.as_ref().and_then(|c| c.get("waystone")).filter(|w| w["tablet"] != true) {
            self.x.waystone_last = Some((crate::clock::now_ms(), w.clone()));
            crate::loyd::guide::with(|g| g.used("waystone"));
        }
        true
    }

    /// The item window's content: the item, and with a build "Passt zu
    /// dir?", with an item worn in its place the comparison.
    fn item_card(&self) -> Option<serde_json::Value> {
        let item = self.x.item_item.as_ref()?;
        // 2.1.54 (A4): runes count in the comparison only when the player turned it on (off by default).
        items::set_runes_count(setting(&self.dir, items::RUNES_KEY).as_deref() == Some("true"));
        let lang = language(&self.dir);
        let mut card = items::card_json(item, &self.item_stats, &lang);
        let who = self.run.character.clone().unwrap_or_default();
        card["example"] = json!(self.x.item_example);
        // 2.1.32: in the campaign more movement speed on boots wins (TEST-23).
        let move_first = !self.x.maps.any(&who);
        card["campaign"] = json!(move_first);
        card["boots"] = json!(item.is_boots());
        let chosen = self.picks.get(&who).and_then(|p| p.slug.as_deref()).and_then(|s| self.builds.get(s));
        // 2.1.38: flasks and charms are compared with the ones worn, never by the build.
        let flask = item.flask();
        card["flask"] = json!(flask.map(|f| match f { items::Flask::Life => "life", items::Flask::Mana => "mana", items::Flask::Charm => "charm" }));
        card["weapon"] = json!(item.weapon());
        // 2.1.47: "Mehr auf loyd.gg" – the German page of a unique or a gem.
        card["page"] = json!(lexikon::page_for(item, &lang));
        let values = chosen.filter(|_| flask.is_none()).map(|b| b.values.clone()).unwrap_or_default();
        card["hasBuild"] = json!(chosen.is_some() && flask.is_none());
        // The build's skills (every language, lower case): a weapon granting one counts more.
        // 2.1.40: also the name 1.0 gives a gem (a sceptre in 1.0 says the new one; gems10.rs).
        let uses: Vec<String> = chosen
            .map(|b| b.gems.iter().flat_map(|g| g.gem.0.values().map(|n| n.trim().to_lowercase()).chain(g.gem.get("en").and_then(gems10::renamed).map(str::to_lowercase))).collect())
            .unwrap_or_default();
        if let Some(b) = chosen.filter(|_| flask.is_none()) {
            card["build"] = json!(b.asc.get(&lang).or_else(|| b.asc.get("en")));
            card["fit"] = items::fit(item, &self.item_stats, &values.want, &values.not).unwrap_or_default();
            // 2.1.38: what to look for later when a better piece is not ideal for the build.
            card["wants"] = json!(values.want.iter().filter(|w| !["life", "res", "move"].contains(&w.as_str())).take(3).collect::<Vec<_>>());
        }
        // 2.1.38c: without a build the class (from the log) says what fits – used for the
        // recommendation, never shown as "Passt zu deinem Build?".
        let cls = self.run.class.as_deref().and_then(builds::class_id).or(chosen.map(|b| b.cls.as_str()));
        if chosen.is_none() && flask.is_none() {
            if let Some(c) = cls {
                let cv = builds::Values::of_class(c);
                card["classFit"] = items::fit(item, &self.item_stats, &cv.want, &cv.not).unwrap_or_default();
            }
        }
        // 2.1.39 (TEST-37, sceptre "Runen-Weber": "Gewährt Fertigkeit: Stufe 5 Skelettkrieger", "Wille: 117",
        // only "Teilweise – Stärke eher nicht" for a skeleton build): the granted skill on top, and when it
        // fits the build (one of its gems, or a minion skill for a minion build) a big plus; spirit counts
        // for minions and auras.
        let want_now: Vec<String> = if chosen.is_some() { values.want.clone() } else { cls.map(|c| builds::Values::of_class(c).want).unwrap_or_default() };
        if let Some((name, level)) = items::granted(item) {
            let fits = flask.is_none() && items::granted_fits(&name, &uses, &want_now);
            card["grants"] = json!({ "name": name, "level": level, "forBuild": fits });
            if fits {
                for k in ["fit", "classFit"] {
                    if card[k].is_object() {
                        card[k]["verdict"] = json!("good");
                        if let Some(g) = card[k]["good"].as_array_mut() {
                            g.insert(0, json!("skill"));
                        }
                    }
                }
            }
        }
        if let Some(sp) = item.props.iter().find(|p| p.key == "spirit") {
            card["spirit"] = json!(sp.value);
            if want_now.iter().any(|w| w == "minion" || w == "spirit") {
                for k in ["fit", "classFit"] {
                    if card[k].is_object() {
                        if let Some(g) = card[k]["good"].as_array_mut() {
                            if !g.iter().any(|x| x == "spirit") {
                                g.push(json!("spirit"));
                            }
                        }
                        if card[k]["verdict"] == "bad" {
                            card[k]["verdict"] = json!("part");
                        }
                    }
                }
            }
        }
        // 2.1.39: every property listed; one that does nothing for the build (else the class)
        // says so in a few words ("bringt dir nichts – du verursachst kein Bluten").
        if flask.is_none() {
            let cv = cls.filter(|_| chosen.is_none()).map(builds::Values::of_class);
            let (want, not) = match &cv { Some(c) => (&c.want, &c.not), None => (&values.want, &values.not) };
            if let Some(list) = card["mods"].as_array_mut() {
                for m in list.iter_mut() {
                    let line = m["line"].as_str().unwrap_or("").to_string();
                    if let Some((kind, tag)) = items::useless(&line, &self.item_stats, &item.lang, want, not) {
                        m["no"] = json!({ "kind": kind, "tag": tag });
                    }
                }
            }
        }
        // 2.1.38c: a weapon of a kind the build (else the class) uses – or one that grants a
        // skill the build uses (then said).
        if let Some(kind) = item.weapon_kind() {
            let words: Vec<String> = chosen.map(|b| b.values.weapons.clone()).filter(|w| !w.is_empty()).or_else(|| cls.map(builds::Values::weapons_of_class)).unwrap_or_default();
            let mut kinds: Vec<&str> = words.iter().filter_map(|w| items::weapon_kind_of(w)).collect();
            kinds.dedup();
            card["weaponKind"] = json!(kind);
            if !kinds.is_empty() {
                card["weaponFits"] = json!(kinds.contains(&kind));
                card["buildKinds"] = json!(kinds);
            }
            // 2.1.39: also a minion skill for a minion build (the sceptre's Skelettkrieger).
            if let Some((name, _)) = items::granted(item).filter(|(n, _)| items::granted_fits(n, &uses, &want_now)) {
                card["skillForBuild"] = json!(name);
            }
        }
        // 2.1.46 (Loyd live, "Todesröcheln" focus for a skeleton build: "Ja" on top, "fällt weg: +1 Kreaturen,
        // Skelettkrieger, Wille" below): a minion build with a sceptre holds the sceptre in its off hand
        // (spirit + minions) – a focus or shield there is not for it, unless the build names that kind.
        if let Some(b) = chosen.filter(|b| item.off_hand() && !item.quiver() && b.values.want.iter().any(|w| w == "minion")) {
            let words: Vec<String> = b.values.weapons.iter().map(|w| w.to_lowercase()).collect();
            let sceptre = words.iter().any(|w| items::weapon_kind_of(w) == Some("sceptre"));
            let c = item.class.to_lowercase();
            let focus = ["foci", "focus", "fokus", "foki", "foyer"].iter().any(|x| c.contains(x));
            let named = words.iter().any(|w| if focus { ["foci", "focus", "fokus", "foki", "foyer"].iter().any(|x| w.contains(x)) } else { ["shield", "schild", "bouclier", "buckler"].iter().any(|x| w.contains(x)) });
            // 2.3.1 (#46): the sceptre in the main hand already – then a focus or shield beside it is right.
            let main_sceptre = self.x.worn.get(&who).is_some_and(|m| {
                let n = if m.contains_key("set1:main") || m.contains_key("set1:off") { 1 } else { 2 };
                m.get(&format!("set{n}:main")).and_then(|t| items::parse(t)).and_then(|i| i.weapon_kind()) == Some("sceptre")
            });
            if sceptre && !named && !main_sceptre {
                card["offNeeds"] = json!("sceptre");
                if card["fit"].is_object() {
                    card["fit"]["verdict"] = json!("bad");
                }
            }
        }
        // 2.1.39: an uncut gem – what to cut from it for the build (cut.rs).
        if let Some((kind, level)) = cut::uncut_of(item) {
            // TEST-38: not "Behalten – Währung", but how to use it.
            card["verdict"] = json!("use");
            card["why"] = json!("uncutUse");
            card["cut"] = match chosen {
                Some(b) => cut::advice(b, kind, level, self.run.level, &lang),
                None => json!({ "kind": kind.key(), "level": level, "noBuild": true }),
            };
        }
        // Crafting-Coach (2.1.31): what the basic currency does with it.
        if self.on(craft::KEY) {
            card["craft"] = craft::advice(item).unwrap_or_default();
        }
        // Wegstein-Check (2.1.31): its modifiers rated for the build.
        if waystone::is_waystone(item) {
            card["waystone"] = waystone::check(item, &values.want);
        }
        if item.wearable() {
            // One place, or two (rings; a hand in two weapon sets): compared
            // with each, and which one it should replace (2.1.31).
            let twice = item.twice();
            let mine = self.x.worn.get(&who);
            // 2.1.38c (TEST: an empty weapon set 2 was "Platz frei" for any weapon): a hand
            // is compared with the weapon set the player uses – set 1, else the one that
            // holds something; an empty set 2 is no free place.
            // 2.1.39: each place with its key – a one-handed weapon is compared with the main
            // hand and, when the set holds a second weapon, with that one in the off hand too.
            let keys: Vec<(u8, String)> = if twice == Some(items::Twice::Set) {
                let holds = |n: u8| mine.is_some_and(|m| m.contains_key(&format!("set{n}:main")) || m.contains_key(&format!("set{n}:off")));
                let n = if !holds(1) && holds(2) { 2 } else { 1 };
                let mut k = vec![(n, item.slot_key(n))];
                let off = format!("set{n}:off");
                let at = |key: &str| mine.and_then(|m| m.get(key)).and_then(|t| items::parse(t));
                // 2.1.46: the off hand also when it is free and the main hand holds a one-handed weapon
                // (a wand, then the sceptre beside it).
                let off_item = at(&off);
                if item.one_handed_weapon() && (off_item.as_ref().is_some_and(|o| o.weapon()) || (off_item.is_none() && at(&format!("set{n}:main")).is_some_and(|m| m.one_handed_weapon()))) {
                    k.push((n, off));
                }
                // 2.1.46 (Loyd live: a sceptre was compared with the wand in the main hand – "fällt weg: +1 zu
                // physischen Zauberfertigkeiten" – and called better): the hand holding the same kind of weapon
                // is the one it is compared with (sceptre ↔ sceptre, wand ↔ wand).
                if k.len() > 1 {
                    let kind = item.weapon_kind();
                    let same: Vec<(u8, String)> = k.iter().filter(|(_, key)| kind.is_some() && at(key).and_then(|w| w.weapon_kind()) == kind).cloned().collect();
                    if !same.is_empty() {
                        k = same;
                    }
                }
                // 2.3.1 (#46): a minion build with a wand and a focus (or shield): the new sceptre goes to the off hand.
                let off = format!("set{n}:off");
                if k.len() == 1 && item.weapon_kind() == Some("sceptre") && values.want.iter().any(|w| w == "minion") && at(&format!("set{n}:main")).and_then(|m| m.weapon_kind()) == Some("wand") && at(&off).is_some_and(|o| o.off_hand()) {
                    k = vec![(n, off)];
                }
                k
            } else {
                (1..=twice.map_or(1, items::Twice::places)).map(|n| (n, item.slot_key(n))).collect()
            };
            let places: Vec<u8> = keys.iter().map(|(n, _)| *n).collect();
            let mut worn: Vec<Option<items::Item>> = keys.iter().map(|(_, k)| mine.and_then(|m| m.get(k)).and_then(|t| items::parse(t))).collect();
            // 2.1.47 (Loyd live: "Dämmer-Pfahl", a staff, was "besser als deine Waffe – anlegen" though it takes the
            // main hand AND the sceptre): a two-hander is compared with both hands of its set together, and losing
            // the off hand is said – a sceptre a minion build needs is a clear no.
            let mut lost_off: Option<serde_json::Value> = None;
            if twice == Some(items::Twice::Set) && item.weapon() && item.hands() != items::Hands::One {
                for (i, (n, key)) in keys.iter().enumerate() {
                    if !key.ends_with(":main") {
                        continue;
                    }
                    let Some(off) = mine.and_then(|m| m.get(&format!("set{n}:off"))).and_then(|t| items::parse(t)) else { continue };
                    // A bow keeps its quiver.
                    if item.hands() == items::Hands::Bow && off.quiver() {
                        continue;
                    }
                    if worn[i].as_ref().is_some_and(|w| w.text.trim() == item.text.trim()) {
                        continue;
                    }
                    let kind = off.off_kind();
                    let spirit = off.props.iter().any(|p| p.key == "spirit");
                    let minion = values.want.iter().any(|w| w == "minion");
                    let item_spirit = item.props.iter().any(|p| p.key == "spirit");
                    lost_off = Some(json!({
                        "name": off.name, "kind": kind, "set": n, "main": worn[i].as_ref().map(|w| w.name.clone()),
                        "needed": chosen.is_some() && minion && (kind == "sceptre" || spirit) && !item_spirit,
                    }));
                    worn[i] = Some(items::Item::with_off_hand(worn[i].as_ref(), &off));
                }
            }
            let same: Option<u8> = worn.iter().zip(&places).find(|(w, _)| w.as_ref().is_some_and(|w| w.text.trim() == item.text.trim())).map(|(_, n)| *n);
            // 2.1.38: always against the piece in the same place; an empty place is "nothing".
            let nothing = items::Item::nothing(item);
            // An off hand where the set's main hand is a two-hander: not free (and not compared).
            let blocked = |n: u8| {
                item.off_hand() && twice == Some(items::Twice::Set) && mine.and_then(|m| m.get(&format!("set{n}:main"))).and_then(|t| items::parse(t)).is_some_and(|m| m.hands() == items::Hands::Two)
            };
            let cmps: Vec<Option<serde_json::Value>> = worn
                .iter()
                .zip(&places)
                .map(|(w, n)| (same.is_none() && !(w.is_none() && blocked(*n))).then(|| items::compare_with(item, w.as_ref().unwrap_or(&nothing), &self.item_stats, &values.want, &values.not, move_first, &uses)))
                .collect();
            // The one the new piece beats most (or an empty place).
            // 2.3.2 (report #49 „Mir wird nicht angezeigt, ob etwas besser ist“): one ring kept, the other hand not known –
            // „the place is free“ hid every comparison. Compared with the ring known; the other hand is said to be unknown.
            let half = twice == Some(items::Twice::Ring) && same.is_none() && worn.iter().flatten().count() == 1;
            let unknown = half.then(|| worn.iter().zip(&places).find(|(w, _)| w.is_none()).map(|(_, n)| *n)).flatten();
            let free_at = worn.iter().zip(&places).position(|(w, n)| w.is_none() && !blocked(*n) && !half);
            let free = free_at.map(|i| places[i]);
            // 2.1.39: by index (two hands of one set have the same set number).
            let best_at = free_at.or_else(|| cmps.iter().enumerate().filter(|(i, _)| !half || worn[*i].is_some()).filter_map(|(i, c)| c.as_ref().map(|c| (c["score"].as_f64().unwrap_or(0.0), i))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, i)| i));
            let best = best_at.map(|i| places[i]);
            let best_cmp = best_at.and_then(|i| cmps.get(i).cloned().flatten());
            let best_hand = best_at.and_then(|i| keys[i].1.split_once(':').map(|(_, h)| h.to_string()));
            // 2.1.46: the label says what it is compared with ("gemerktes Teil (Zepter)", not the new one's class).
            let slot = best_at.and_then(|i| worn.get(i).cloned().flatten()).map_or_else(|| item.class.clone(), |w| w.class);
            card["worn"] = json!({
                "slot": slot,
                // 2.1.51b: the place's kind („helm“ …) – „dein Helm ist besser“.
                "kind": gearsetup::kind(&item),
                "upgraded": self.x.item_upgraded.is_some() && same.is_some(),
                "twice": twice.map(|t| match t { items::Twice::Ring => "ring", items::Twice::Set => "set", items::Twice::Charm => "charm" }),
                "has": worn.iter().any(Option::is_some),
                "places": worn.iter().map(Option::is_some).collect::<Vec<_>>(),
                // 2.1.32: what is kept in each place (its × removes it).
                "names": worn.iter().map(|w| w.as_ref().map(|w| w.name.clone())).collect::<Vec<_>>(),
                "same": same.is_some(),
                "sameAt": same,
                "best": best,
                "compare": best_cmp,
                // 2.1.38: the place it goes to holds nothing (kept) – compared with nothing.
                "empty": same.is_none() && free.is_some() && lost_off.is_none(),
                // 2.3.2: rings – the hand nothing is kept for, while the other one is (`compare` is with that one).
                "unknown": unknown,
                // 2.3.2: one ring at both hands (2.3.0 and 2.3.1 kept it twice when Ctrl+C came twice) and this is another one:
                // „Das ist mein rechter Ring“ is offered at once.
                "doubled": twice == Some(items::Twice::Ring) && same.is_none() && worn.len() == 2 && worn[0].as_ref().zip(worn[1].as_ref()).is_some_and(|(a, b)| a.text.trim() == b.text.trim()),
                "lostOff": lost_off,
            });
            // 2.1.35: a weapon set shown whole – main hand and off hand.
            if twice == Some(items::Twice::Set) {
                card["worn"]["hand"] = json!(if item.off_hand() { "off" } else { "main" });
                // 2.1.39: two weapons in a set – the one-handed weapon may go to the off hand.
                card["worn"]["oneHand"] = json!(item.one_handed_weapon());
                card["worn"]["bestHand"] = json!(best_hand);
                card["worn"]["sameHand"] = json!(keys.iter().zip(&worn).find(|(_, w)| w.as_ref().is_some_and(|w| w.text.trim() == item.text.trim())).and_then(|((_, k), _)| k.split_once(':').map(|(_, h)| h.to_string())));
                card["worn"]["sets"] = json!([1u8, 2].iter().map(|n| set_json(mine, *n)).collect::<Vec<_>>());
            }
            // 2.1.53 (a report, 21:21: „als Hunter sagt er mir, ein Schild in der Off Hand sei besser“ – a bow build):
            // what the off hand may hold follows the weapon in the main hand (the game's data, Path of Building
            // Bases: a bow is two-handed and holds a quiver; staff, crossbow, quarterstaff and the two-handers
            // nothing; a quiver needs a bow). The main hand kept in the set compared with, else the build's weapons.
            if item.off_hand() {
                let n = keys.first().map_or(1, |(n, _)| *n);
                let main = mine.and_then(|m| m.get(&format!("set{n}:main"))).and_then(|t| items::parse(t));
                let build_hands: Vec<items::Hands> = chosen
                    .map(|b| b.values.weapons.iter().filter(|w| items::weapon_kind_of(w).is_some()).map(|w| items::hands_of_kind(if w.to_lowercase().contains("two-hand") || w.to_lowercase().contains("zweihand") { "two-hand" } else { items::weapon_kind_of(w).unwrap_or("") })).collect())
                    .unwrap_or_default();
                let hands = main.as_ref().filter(|m| m.weapon()).map(items::Item::hands).or_else(|| {
                    // Only when the build's weapons agree (all bows, all two-handed).
                    build_hands.first().copied().filter(|h| *h != items::Hands::One && build_hands.iter().all(|x| x == h))
                });
                if let Some(why) = items::off_hand_blocked(hands, item) {
                    card["offNeeds"] = json!(why);
                    card["worn"]["compare"] = serde_json::Value::Null;
                    card["worn"]["best"] = serde_json::Value::Null;
                    if card["fit"].is_object() {
                        card["fit"]["verdict"] = json!("bad");
                    }
                }
            }
        }
        Some(card)
    }

    /// 2.1.35: × at one hand of a weapon set ("main" or "off").
    pub fn unwear_hand(&mut self, place: u8, hand: &str) {
        if !["main", "off"].contains(&hand) {
            return;
        }
        let who = self.run.character.clone().unwrap_or_default();
        self.gear_drop(&who, &format!("set{}:{hand}", place.clamp(1, 2)));
    }

    /// "📌 Das trage ich": the item shown is the one worn in its place now.
    /// 2.1.39: `hand` "off" puts a one-handed weapon into the off hand (two weapons in a set).
    /// 2.3.2 (report #49): `place` 0 for a ring – one click, no question: the first left, the second right, then the weaker one.
    pub fn wear_item(&mut self, place: u8, hand: Option<&str>) {
        // An example ("Beispiel zeigen") is never kept as worn (TEST-23).
        if self.x.item_example {
            return;
        }
        let Some(item) = self.x.item_item.as_ref().filter(|i| i.wearable()) else { return };
        let who = self.run.character.clone().unwrap_or_default();
        let ring = item.twice() == Some(items::Twice::Ring);
        let kept = |n: u8| self.x.worn.get(&who).and_then(|m| m.get(&item.slot_key(n))).cloned();
        let place = if ring && place == 0 {
            let best = self.item.as_ref().and_then(|i| i["worn"]["best"].as_u64()).map_or(1, |n| n as u8);
            [1, 2].into_iter().find(|n| kept(*n).is_none()).unwrap_or(best)
        } else {
            place.max(1)
        };
        let key = item.slot_key_in(place, hand);
        let text = item.text.clone();
        self.x.ring_out = kept(place).filter(|t| ring && *t != text).map(|t| (text.clone(), t));
        wear_into(self.x.worn.entry(who).or_default(), &key, text);
        let _ = crate::atomic_file::write(&self.file(WORN), serde_json::to_string_pretty(&self.x.worn).unwrap_or_default().as_bytes());
        self.item = self.item_card();
        self.item_seq += 1;
        crate::loyd::guide::with(|g| g.used("wornItem"));
        // 2.1.53: a piece kept as yours – a success (support.rs).
        support::with(&self.dir, |s| s.success(crate::clock::now_ms()));
    }

    /// 2.3.2: „Doch rechter Ring?“ – the ring shown goes to the other hand. What it had replaced comes back to its place;
    /// else the two change over. Nothing is lost.
    pub fn wear_other(&mut self) {
        let Some(item) = self.x.item_item.clone().filter(|i| i.twice() == Some(items::Twice::Ring) && !self.x.item_example) else { return };
        let who = self.run.character.clone().unwrap_or_default();
        let Some(m) = self.x.worn.get_mut(&who) else { return };
        let Some(from) = [1u8, 2].into_iter().find(|n| m.get(&item.slot_key(*n)).is_some_and(|t| t.trim() == item.text.trim())) else { return };
        let (here, there) = (item.slot_key(from), item.slot_key(3 - from));
        let Some(text) = m.remove(&here) else { return };
        let beside = m.remove(&there);
        let back = match self.x.ring_out.take().filter(|(t, _)| *t == text) {
            Some((_, old)) => {
                self.x.ring_out = beside.map(|b| (text.clone(), b));
                Some(old)
            }
            None => beside,
        };
        m.insert(there, text);
        if let Some(t) = back {
            m.insert(here, t);
        }
        self.save_worn();
        self.item = self.item_card();
        self.item_seq += 1;
    }

    /// 2.1.53: the support line now (support.rs): in town or the hideout, in a success moment, as often as allowed.
    pub fn support_due(&self, now: i64) -> Option<u32> {
        let calm = self.game_running && self.run.area_id.as_deref().is_some_and(is_town_id);
        let off = setting(&self.dir, &format!("{}support", context::OFF_PREFIX)).as_deref() == Some("true");
        support::with(&self.dir, |s| s.due(now, &support::today(now), calm, off))
    }

    /// 2.1.53: „❤️ Loyd unterstützen“ – "open" (an amount: 2, 5, 10 or 0 = none; PayPal in the browser, then
    /// 30 days quiet and „Danke dir!“ once), "close" (×, this moment), "never".
    pub fn support_do(&mut self, op: &str, amount: &str) {
        match op {
            "open" => {
                let Some(url) = amount.parse::<u32>().ok().and_then(support::link) else { return };
                open_in_browser(&url);
                let now = crate::clock::now_ms();
                support::with(&self.dir, |s| s.clicked(now));
                if support::with(&self.dir, support::Support::thanks) {
                    self.push_note(support::thanks_text(&language(&self.dir)).to_string(), "info", 6_000, now);
                }
            }
            "close" => support::with(&self.dir, support::Support::close),
            "never" => set_setting(&format!("{}support", context::OFF_PREFIX), "true"),
            _ => return,
        }
        self.changed();
    }

    /// 2.1.32: × at a kept place in the item window: that place is free again.
    pub fn unwear_item(&mut self, place: u8) {
        let Some(key) = self.x.item_item.as_ref().filter(|i| i.wearable()).map(|i| i.slot_key(place)) else { return };
        let who = self.run.character.clone().unwrap_or_default();
        self.gear_drop(&who, &key);
        self.item = self.item_card();
        self.item_seq += 1;
    }

    /// "Meine Ausrüstung" (2.1.32): everything kept as worn, the character
    /// playing now first; each place with the item's name.
    pub fn gear_json(&self) -> serde_json::Value {
        let now = self.run.character.clone().unwrap_or_default();
        let mut who: Vec<&String> = self.x.worn.keys().collect();
        who.sort_by_key(|w| (**w != now, (*w).clone()));
        json!({
            "lang": language(&self.dir),
            "now": now,
            "chars": who.iter().filter_map(|w| {
                let m = self.x.worn.get(*w)?;
                let list: Vec<serde_json::Value> = m.iter().map(|(k, text)| {
                    let it = items::parse(text);
                    // "ringe#2", or a weapon set's hand "set1:main" (2.1.35).
                    let (slot, n, hand) = match k.strip_prefix("set").and_then(|r| r.split_once(':')) {
                        Some((n, h)) => ("", n.parse::<u8>().ok(), Some(h.to_string())),
                        None => k.split_once('#').map_or((k.as_str(), None, None), |(s, n)| (s, n.parse::<u8>().ok(), None)),
                    };
                    json!({
                        "key": k,
                        "class": it.as_ref().map_or(slot.to_string(), |i| i.class.clone()),
                        "n": n,
                        "hand": hand,
                        "ring": it.as_ref().is_some_and(|i| i.twice() == Some(items::Twice::Ring)),
                        "name": it.as_ref().map(|i| i.name.clone()).unwrap_or_default(),
                    })
                }).collect();
                (!list.is_empty()).then(|| json!({ "who": w, "items": list }))
            }).collect::<Vec<_>>(),
        })
    }

    /// One kept piece removed ("" for all of a character, `who` "*" for all).
    /// 2.1.51: how many pieces the character playing now has kept.
    pub fn gear_kept(&self) -> usize {
        self.x.worn.get(&self.run.character.clone().unwrap_or_default()).map_or(0, |m| m.len())
    }

    pub(super) fn save_worn(&self) {
        let _ = crate::atomic_file::write(&self.file(WORN), serde_json::to_string_pretty(&self.x.worn).unwrap_or_default().as_bytes());
    }

    /// 2.1.51: a press in the gear setup: "start", "later" (the offer: not again by itself), "stop" (×).
    /// 2.1.51b (any order): "set1"/"set2" answer the question for a weapon, "twin" the one for a ring kept already (2.3.2),
    /// "nothing" („Trage nichts“ at the place still empty: freed), "finish" („Fertig“).
    pub fn gear_setup_do(&mut self, op: &str, now: i64) {
        let who = self.run.character.clone().unwrap_or_default();
        match op {
            "start" => {
                self.x.gear_setup = Some(gearsetup::Run::new(now));
                set_setting(gearsetup::ASKED_KEY, "true");
                crate::loyd::guide::with(|g| g.used("gearSetup"));
            }
            "later" => set_setting(gearsetup::ASKED_KEY, "true"),
            "nothing" => {
                let Some(at) = self.x.gear_setup.as_mut().and_then(|r| r.nothing(now)) else { return };
                if let Some(m) = self.x.worn.get_mut(&who) {
                    m.retain(|k, t| !gearsetup::holds(gearsetup::STEPS[at], k, t));
                }
                self.save_worn();
            }
            "set1" | "set2" => {
                let Some(r) = self.x.gear_setup.as_mut() else { return };
                let Some(ask) = r.ask.clone() else { return };
                let Some(item) = items::parse(&ask.text) else { return };
                r.answered(&ask.text, now);
                match ask.at {
                    // 2.3.1: kept in the other set meanwhile – over to the one said.
                    Some(at) => {
                        r.last = Some(at);
                        if (op == "set1") != (at < 10) {
                            self.gear_setup_other(now);
                        }
                    }
                    None => {
                        let at = r.weapon_place(if op == "set1" { 1 } else { 2 }, &item);
                        self.gear_setup_keep(at, &item, now);
                    }
                }
            }
            // 2.3.2: „Ja, zwei gleiche“ – the same ring at the other hand too.
            "twin" => {
                let Some((at, item)) = self.x.gear_setup.as_mut().and_then(|r| r.twin.take()) else { return };
                self.gear_setup_keep(if at == 6 { 7 } else { 6 }, &item, now);
            }
            // 2.3.1 (#46): „doch Set II?“ – the last weapon or ring to the other set or hand.
            "other" => self.gear_setup_other(now),
            // The one kept before the last (its time still runs).
            "other2" => {
                if let Some(r) = self.x.gear_setup.as_mut() {
                    r.pick_before();
                }
                self.gear_setup_other(now);
            }
            "finish" => {
                if let Some(r) = self.x.gear_setup.as_mut() {
                    r.finish(now);
                }
            }
            // 2.3.1 (#43): said over the game for a moment (`gearsetup::Run::note`).
            "stop" => {
                if let Some(r) = self.x.gear_setup.as_mut() {
                    r.stopped = Some(now);
                    r.done_at = None;
                }
            }
            _ => return,
        }
        self.changed();
    }

    /// 2.1.51: a copy during the gear setup. 2.1.51b: its place from its class; a weapon without room in set I asks
    /// (two buttons), a ring never (2.3.2); a flask or charm is kept without a place; a piece kept already just says so.
    fn gear_setup_take(&mut self, item: items::Item, now: i64) {
        let Some(r) = self.x.gear_setup.as_ref() else { return };
        let who = self.run.character.clone().unwrap_or_default();
        let took = r.place_for(&item);
        // The same piece again (a ring or weapon kept already): no question.
        let same = self.x.worn.get(&who).and_then(|m| m.iter().find(|(_, t)| **t == item.text).map(|(k, _)| k.clone()));
        let same_at = same.and_then(|k| (0..gearsetup::STEPS.len()).find(|i| gearsetup::holds(gearsetup::STEPS[*i], &k, &item.text)));
        // 2.3.2 (report #49): a ring copied twice was kept at both hands. Kept this round already: asked; kept from before
        // (two the same: the one not seen yet this round): it stays where it is.
        if gearsetup::kind(&item) == Some("ring") {
            let at: Vec<usize> = [6, 7].into_iter().filter(|i| self.x.worn.get(&who).is_some_and(|m| m.get(&gearsetup::key(gearsetup::STEPS[*i], &item)) == Some(&item.text))).collect();
            if let Some(first) = at.first() {
                let fresh = at.iter().copied().find(|i| r.slots[*i] != gearsetup::Slot::Kept);
                if let Some(i) = fresh {
                    self.gear_setup_keep(i, &item, now);
                } else if let Some(r) = self.x.gear_setup.as_mut() {
                    // Both hands hold it already: nothing to ask.
                    r.twin = (at.len() == 1).then(|| (*first, item.clone()));
                    r.not_gear = false;
                    r.last_at = now;
                    self.changed();
                }
                return;
            }
        }
        match (took, same_at) {
            (gearsetup::Took::Ask | gearsetup::Took::Auto(_), Some(at)) | (gearsetup::Took::Place(at) | gearsetup::Took::Auto(at), _) => {
                self.gear_setup_keep(at, &item, now);
                return;
            }
            (gearsetup::Took::Ask, None) => {
                // 2.3.1 (#46): kept in set II meanwhile, when it fits there – an unanswered question loses nothing.
                let at = r.fits_set(2, &item);
                if let Some(at) = at {
                    self.gear_setup_keep(at, &item, now);
                }
                if let Some(r) = self.x.gear_setup.as_mut() {
                    r.asked(gearsetup::Ask { kind: "weapon", name: item.name.clone(), text: item.text.clone(), at: r.last.or(at).filter(|_| at.is_some()) }, now);
                }
            }
            (gearsetup::Took::Flask, _) => {
                let m = self.x.worn.entry(who).or_default();
                let key = if item.twice() == Some(items::Twice::Charm) {
                    (1..=3).map(|n| item.slot_key(n)).find(|k| !m.contains_key(k)).unwrap_or_else(|| item.slot_key(1))
                } else {
                    item.slot()
                };
                m.insert(key, item.text.clone());
                self.save_worn();
                if let Some(r) = self.x.gear_setup.as_mut() {
                    r.flask(&item.name, now);
                }
            }
            (gearsetup::Took::NotGear, _) => {
                if let Some(r) = self.x.gear_setup.as_mut() {
                    r.not_gear = true;
                    r.twin = None;
                    r.saved = None;
                    r.last_at = now;
                }
            }
        }
        self.changed();
    }

    /// 2.1.51b: the piece kept at place `at` (index into gearsetup::STEPS).
    fn gear_setup_keep(&mut self, at: usize, item: &items::Item, now: i64) {
        let who = self.run.character.clone().unwrap_or_default();
        let key = gearsetup::key(gearsetup::STEPS[at], item);
        let out = self.x.worn.get(&who).and_then(|m| m.get(&key)).filter(|t| **t != item.text).and_then(|t| items::parse(t));
        let swapped = wear_into(self.x.worn.entry(who).or_default(), &key, item.text.clone());
        self.save_worn();
        if let Some(r) = self.x.gear_setup.as_mut() {
            // 2.3.2: the ring it took the place of comes back with „Doch rechter Ring?“. Not where the other hand's ring was copied
            // this round and this hand's not yet: then the two just copied change over (what was here before was old).
            if at == 6 || at == 7 {
                let seen = |i: usize| r.slots[i] == gearsetup::Slot::Kept;
                r.ring_out = out.filter(|_| seen(at) || !seen(13 - at));
            }
            r.place(at, &item.name, Some(item), now);
            if at >= 6 {
                r.auto(at, &item.name, now);
            }
            if swapped {
                r.swap_hands(if at >= 10 { 2 } else { 1 });
            }
        }
        crate::loyd::guide::with(|g| g.used("wornItem"));
        self.changed();
    }

    /// 2.3.1 (#46): the last weapon or ring kept by itself goes to the other set or hand; what is there and cannot stay
    /// beside it changes over too – nothing is lost.
    fn gear_setup_other(&mut self, now: i64) {
        let who = self.run.character.clone().unwrap_or_default();
        let Some(r) = self.x.gear_setup.as_mut() else { return };
        let Some(at) = r.last else { return };
        let m = self.x.worn.entry(who).or_default();
        if at < 8 {
            let (from, to) = (at, if at == 6 { 7 } else { 6 });
            let key_of = |m: &std::collections::BTreeMap<String, String>, at: usize| m.iter().find(|(k, t)| gearsetup::holds(gearsetup::STEPS[at], k, t)).map(|(k, _)| k.clone());
            let Some((text, item)) = key_of(m, from).and_then(|k| m.remove(&k)).and_then(|t| items::parse(&t).map(|i| (t, i))) else { return };
            // 2.3.2: a third ring took a hand – then that ring is still worn, and the other hand's is the one gone.
            let beside = key_of(m, to).and_then(|k| m.remove(&k));
            let beside = match r.ring_out.take().filter(|_| r.ring == Some(from)) {
                Some(i) => {
                    r.ring_out = beside.and_then(|t| items::parse(&t));
                    Some(i.text)
                }
                None => beside,
            };
            m.insert(item.slot_key(if to == 6 { 1 } else { 2 }), text);
            r.free(from);
            if let Some(other) = beside.and_then(|t| items::parse(&t)) {
                m.insert(other.slot_key(if from == 6 { 1 } else { 2 }), other.text.clone());
                r.place(from, &other.name, None, now);
            }
            r.place(to, &item.name, None, now);
            r.auto(to, &item.name, now);
            self.save_worn();
            self.changed();
            return;
        }
        let Some(item) = r.held[at - 8].clone() else { return };
        let (from, to): (u8, u8) = if at < 10 { (1, 2) } else { (2, 1) };
        let hand = |at: usize| if at % 2 == 0 { "main" } else { "off" };
        let before = r.clone();
        r.free(at);
        if let Some(p) = r.fits_set(to, &item) {
            m.remove(&format!("set{from}:{}", hand(at)));
            self.gear_setup_keep(p, &item, now);
            return;
        }
        // No room beside what is there: the two sets change places.
        *r = before;
        for h in ["main", "off"] {
            let (a, b) = (m.remove(&format!("set{from}:{h}")), m.remove(&format!("set{to}:{h}")));
            if let Some(t) = a {
                m.insert(format!("set{to}:{h}"), t);
            }
            if let Some(t) = b {
                m.insert(format!("set{from}:{h}"), t);
            }
        }
        r.swap_sets();
        let new_at = if at < 10 { at + 2 } else { at - 2 };
        r.saved = Some((gearsetup::STEPS[new_at].into(), item.name.clone()));
        r.auto(new_at, &item.name, now);
        r.last_at = now;
        self.save_worn();
        self.changed();
    }

    /// 2.3.1 (#43): the setup's note over the game, in every view.
    fn setup_json(&self, now: i64) -> Option<serde_json::Value> {
        let n = self.x.gear_setup.as_ref()?.note(now, &language(&self.dir))?;
        let main = n.buttons.len() > 1;
        let buttons: Vec<serde_json::Value> = n.buttons.iter().map(|(t, op)| json!({ "t": t, "op": op, "p": main && !matches!(*op, "stop" | "other2") })).collect();
        Some(json!({ "text": n.text, "head": n.head, "kind": "setup", "quest": true, "ok": n.ok, "buttons": buttons }))
    }

    pub fn gear_drop(&mut self, who: &str, key: &str) {
        if who == "*" {
            self.x.worn.clear();
        } else if key.is_empty() {
            self.x.worn.remove(who);
        } else if let Some(m) = self.x.worn.get_mut(who) {
            m.remove(key);
            if m.is_empty() {
                self.x.worn.remove(who);
            }
        }
        let _ = crate::atomic_file::write(&self.file(WORN), serde_json::to_string_pretty(&self.x.worn).unwrap_or_default().as_bytes());
        if self.x.item_item.is_some() {
            self.item = self.item_card();
            self.item_seq += 1;
        }
    }

    /// "Wusstest du schon?": a tip for the card, only in town, if on.
    fn tip_now(&self, now: i64) -> Option<String> {
        if setting(&self.dir, crate::loyd::guide::TIPS_KEY).as_deref() == Some("false") {
            return None;
        }
        let in_town = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref()).is_some_and(|a| a.town);
        crate::loyd::guide::with(|g| g.tip(&language(&self.dir), in_town, now)).flatten()
    }

    /// For the item window.
    pub fn item_json(&self) -> serde_json::Value {
        // 2.1.37b: the one recommendation, never against the answer on top (items::recommend).
        let rec = self.item.as_ref().map(|i| items::recommend(i, &json!(self.x.item_price)));
        let lang = language(&self.dir);
        // 2.1.48: next to the price button, the price key as set ("oder Strg+D über dem Item").
        let price_key = (self.x.item_price.as_ref().is_some_and(|p| p["state"] == "ask"))
            .then(|| keys::labels(&self.dir).into_iter().find(|(a, _)| *a == keys::Action::PriceCheck).map(|(_, l)| l))
            .flatten()
            .filter(|l| !l.is_empty())
            .map(|l| if lang == "de" { l.replace("Ctrl+", "Strg+") } else { l });
        let filters: Vec<serde_json::Value> = self.x.price_filters.iter().map(price::Filter::json).collect();
        // 2.1.50 (NACHTEST 4): the player's own choice first; else folded only in a new install's
        // "Einfach" – open in Profi and in every install from before.
        let details = details_open(setting(&self.dir, ITEM_DETAILS_KEY).as_deref());
        // 2.1.50 (text diet): "Esc oder Klick ins Spiel schließt." for the first three items of a start.
        let close_hint = self.x.item_no <= 3;
        // 2.1.53 (TEST-53): right where the success happened – under „✓ Gemerkt“ in the item window too.
        let support = self.support_due(crate::clock::now_ms());
        json!({ "seq": self.item_seq, "lang": lang, "item": self.item, "price": self.x.item_price, "rec": rec, "priceKey": price_key, "priceFilters": filters, "details": details, "closeHint": close_hint, "gearKept": self.gear_kept(), "support": support })
    }

    /// The note showing now, for the callout window.
    pub fn callout_json(&self, now: i64) -> serde_json::Value {
        let sound = self.sound_json();
        // 2.3.1: „Item-Check ist aus – einschalten?“ with its two buttons.
        if self.note_kind_now(now) == Some("itemoff") {
            let (text, buttons) = itemback::hint_words(&language(&self.dir));
            return json!({ "text": text, "left": self.x.item_off.until - now, "kind": "itemoff", "buttons": buttons, "sound": sound });
        }
        // 2.3.1 (#43): the gear setup runs – no item window comes, and here it says why.
        if self.note_kind_now(now) == Some("setup") {
            if let Some(mut v) = self.setup_json(now) {
                v["sound"] = sound;
                return v;
            }
        }
        // 2.3.1: overlays left out for want of room – with „Doch zeigen“.
        if self.note_kind_now(now) == Some("dropped") {
            let lang = language(&self.dir);
            let names: Vec<&str> = self.x.layout.dropped.iter().map(|p| parts::part_name(p, &lang)).collect();
            let (text, buttons) = dropped_words(&names, &lang);
            return json!({ "text": text, "left": self.x.drop_until - now, "kind": "dropped", "buttons": buttons, "sound": sound });
        }
        match self.note_kind_now(now) {
            Some("who") => return self.who_json(&language(&self.dir)),
            Some("paused") => return self.paused_json(&language(&self.dir)),
            _ => {}
        }
        if self.note_kind_now(now) == Some("pane") {
            let (text, never) = pane_hint(&language(&self.dir));
            return json!({ "text": text, "left": panes::hint_left(now), "kind": "pane", "buttons": [never], "sound": sound });
        }
        if let Some((text, until)) = self.callout.as_ref().filter(|(_, u)| *u > now) {
            return json!({ "text": text, "left": until - now, "kind": "warn", "sound": sound });
        }
        match self.notes.iter().find(|(_, _, from, until)| *from <= now && now < *until) {
            Some((text, kind, from, until)) => {
                let mut v = json!({ "text": text, "left": until - now, "kind": kind, "id": from, "sound": sound });
                // 2.1.48: the update note's buttons.
                if *kind == "update" {
                    v["buttons"] = json!(attention::update_buttons(self.x.update_note.is_some_and(|(store, _)| store), &language(&self.dir)));
                }
                v
            }
            None => json!({ "text": null }),
        }
    }

    /// Build-Begleiter on (Settings → Spiele & Verbindung)?
    pub fn build_on(&self) -> bool {
        self.x.build_on_now || setting(&self.dir, builds::KEY).as_deref() != Some("false")
    }

    /// 2.1.51c (Meldung 1, 14.12.: loyd.gg merged its 1.0 previews into its builds, builds.json `nachfolger`):
    /// a build kept under an old slug moves to the one that took its place – its progress with it – and the
    /// player playing now reads „Dein Build heißt jetzt …“. A slug that is gone with no successor stays as it
    /// is: the card then shows the picker (nothing blocks choosing). Returns how many moved.
    /// 2.3.1: every kept tick at the step it stands for (keep.rs) – at the start, before and after new build data, and
    /// with every save. True: a tick moved or went.
    pub fn settle_picks(&mut self) -> bool {
        let mut moved = false;
        for pick in self.picks.values_mut() {
            for (slug, p) in pick.builds.iter_mut() {
                if let Some(b) = self.builds.get(slug) {
                    moved |= keep::settle(b, p);
                }
            }
        }
        moved
    }

    pub fn migrate_picks(&mut self, now: i64) -> usize {
        let lang = language(&self.dir);
        let who = self.run.character.clone();
        let mut moved = 0;
        let mut note = None;
        for (name, pick) in self.picks.iter_mut() {
            let Some(cur) = pick.slug.clone() else { continue };
            let mine = who.as_deref() == Some(name.as_str());
            // 2.1.52 (NACHFOLGER-RUECKNAHME.md): the build kept before is there again (and no successor's any
            // more) while the pick still is the successor it was moved to: back, with its progress.
            if let Some(old) = pick.before.clone() {
                if let Some(b) = self.builds.get(&old).filter(|_| !self.builds.successors.contains_key(&old)) {
                    pick.slug = Some(old.clone());
                    if !pick.builds.contains_key(&old) {
                        if let Some(p) = pick.builds.get(&cur).cloned() {
                            pick.builds.insert(old.clone(), p);
                        }
                    }
                    pick.before = None;
                    moved += 1;
                    if mine {
                        note = Some(back_note(b, &lang));
                    }
                    continue;
                }
            }
            let Some(new) = self.builds.successors.get(&cur).and_then(|s| self.builds.get(s)) else { continue };
            pick.slug = Some(new.slug.clone());
            // 2.1.52: copied, never moved – the old build's progress stays for when it comes back.
            if let Some(p) = pick.builds.get(&cur).cloned() {
                pick.builds.entry(new.slug.clone()).or_insert(p);
            }
            pick.before = Some(cur);
            moved += 1;
            if mine {
                let title = new.title.get(&lang).unwrap_or(new.slug.as_str()).to_string();
                note = Some(match lang.as_str() {
                    "en" => format!("✨ Your build is now called „{title}“ – loyd.gg merged it into the 1.0 build."),
                    "fr" => format!("✨ Ton build s’appelle maintenant « {title} » – loyd.gg l’a fusionné avec le build 1.0."),
                    _ => format!("✨ Dein Build heißt jetzt „{title}“ – loyd.gg hat ihn mit dem 1.0-Build zusammengelegt."),
                });
            }
        }
        if moved > 0 {
            crate::loyd::diag::line(&format!("poe2 builds: {moved} kept build(s) moved to their successor"));
        }
        // 2.3.1: new build data – the ticks go with their steps, and the points the log showed are looked for again.
        let mut settled = self.settle_picks();
        if self.build_on() {
            for (name, seen) in &self.passives {
                let Some(pick) = self.picks.get_mut(name) else { continue };
                let Some(b) = pick.slug.as_ref().and_then(|s| self.builds.get(s)) else { continue };
                settled |= pick.progress().is_some_and(|p| passives::refresh(b, p, seen));
            }
        }
        if settled {
            crate::loyd::diag::line("poe2 builds: ticks moved with their steps");
        }
        let marked = self.picks.values().any(|p| p.builds.values().any(|b| !b.marks.is_empty()));
        if moved > 0 || settled || marked {
            self.save_picks();
        }
        if let Some(text) = note {
            self.push_note(text, "build", 10_000, now);
        }
        moved
    }

    /// 2.3.1, once at the first start after the update: the ticks of 2.3.0 by the list they were made in (oldticks.rs).
    pub fn rescue_picks(&mut self) {
        match setting(&self.dir, oldticks::DONE_KEY).as_deref() {
            None => {}
            Some(v) => {
                self.x.picks_hint = v == "hint";
                return;
            }
        }
        let known = oldticks::Known::read(&self.dir, crate::loyd::backup::default_root().as_deref(), &self.build_fields);
        self.x.picks_hint = self.rescue_picks_with(&known);
        set_setting(oldticks::DONE_KEY, if self.x.picks_hint { "hint" } else { "done" });
    }

    /// 2.4.0, once at the first start after the update: the ways 1.0.1 changed (waymove.rs).
    pub fn carry_ways_once(&mut self) {
        if setting(&self.dir, waymove::DONE_KEY).is_some() {
            return;
        }
        let n = self.carry_ways();
        if n > 0 {
            crate::loyd::diag::line(&format!("poe2 builds: the way of 1.0.1 – {n} characters' progress carried over"));
            self.save_picks();
        }
        set_setting(waymove::DONE_KEY, "true");
    }

    pub fn carry_ways(&mut self) -> usize {
        let level = |who: &str| if self.run.character.as_deref() == Some(who) { self.run.level } else { self.x.others.get(who).map_or(0, |r| r.level) };
        waymove::carry_all(&mut self.picks, &self.builds, level)
    }

    /// The same with what is known given. True: the player should look over the ticks.
    pub fn rescue_picks_with(&mut self, known: &oldticks::Known) -> bool {
        if self.picks.is_empty() {
            return false;
        }
        oldticks::keep_a_copy(&self.dir);
        let found = oldticks::rescue(&mut self.picks, known);
        if found.ticks == 0 {
            return false;
        }
        self.settle_picks();
        let mut gone = 0;
        for (who, pick) in self.picks.iter_mut() {
            let Some(b) = pick.slug.as_ref().and_then(|s| self.builds.get(s)) else { continue };
            // The points the log showed: found again by the game's own numbers.
            if let (Some(seen), Some(p)) = (self.passives.get(who), pick.progress()) {
                passives::refresh(b, p, seen);
            }
            gone += pick.progress().map_or(0, |p| p.gone.len());
        }
        self.save_picks();
        crate::loyd::diag::line(&format!("poe2 builds: ticks of 2.3.0 read by their old list, once: {found:?}, steps gone {gone}"));
        found.unsure > 0 || gone > 0
    }

    /// The hint after it, once – from the moment it can be seen in the game.
    pub fn picks_hint_now(&mut self, now: i64) {
        if !self.x.picks_hint || self.x.unseen || !self.game_running || self.x.in_menu || self.x.layout.edit || demo::on() || !self.build_on() {
            return;
        }
        self.x.picks_hint = false;
        self.push_note(oldticks::hint(&language(&self.dir)).to_string(), "build", oldticks::HINT_MS, now);
        set_setting(oldticks::DONE_KEY, "done");
    }

    /// 2.1.52 (NACHFOLGER-RUECKNAHME.md): a player 2.1.51 moved to a successor (no `vorher` kept) – asked once
    /// „Hattest du vorher „…“?“ while the old build is there again: (old slug, its title, the successor's title).
    pub fn build_back_question(&self) -> Option<serde_json::Value> {
        if self.x.back_asked || setting(&self.dir, builds::ASKED_BACK_KEY).as_deref() == Some("true") {
            return None;
        }
        let lang = language(&self.dir);
        let who = self.run.character.as_deref()?;
        let pick = self.picks.get(who).filter(|p| p.before.is_none())?;
        let cur = pick.slug.as_deref()?;
        let (old, _) = builds::RESTORED.iter().find(|(_, new)| *new == cur)?;
        let ob = self.builds.get(old).filter(|_| !self.builds.successors.contains_key(*old))?;
        let nb = self.builds.get(cur)?;
        Some(json!({ "old": old, "oldTitle": ob.title.get(&lang).unwrap_or(old), "newTitle": nb.title.get(&lang).unwrap_or(cur) }))
    }

    /// 2.1.52: the answer – "restore" (back to the old build, its progress from the successor when it has
    /// none) or "keepnew"; asked once either way.
    pub fn build_back_answer(&mut self, op: &str) {
        let Some(q) = self.build_back_question() else { return };
        set_setting(builds::ASKED_BACK_KEY, "true");
        self.x.back_asked = true;
        if op != "restore" {
            return;
        }
        let Some(who) = self.run.character.clone() else { return };
        let old = q["old"].as_str().unwrap_or_default().to_string();
        let Some(b) = self.builds.get(&old).cloned() else { return };
        if let Some(pick) = self.picks.get_mut(&who) {
            let cur = pick.slug.clone().unwrap_or_default();
            if !pick.builds.contains_key(&old) {
                if let Some(p) = pick.builds.get(&cur).cloned() {
                    pick.builds.insert(old.clone(), p);
                }
            }
            pick.slug = Some(old);
            pick.before = None;
        }
        self.save_picks();
        let lang = language(&self.dir);
        self.push_note(back_note(&b, &lang), "build", 10_000, crate::clock::now_ms());
        self.build_file_follows(crate::clock::now_ms());
    }

    /// 2.1.51c (Meldung 1: „Das Build im Build Planner ändert sich nicht“): the game's Build Planner only
    /// has what „Im Spiel anzeigen“ wrote. Once the player used it, a new build is written there at once
    /// too (its own file, never over a file that is not ours) – with where to pick it in the game.
    fn build_file_follows(&mut self, now: i64) {
        if !crate::loyd::guide::with(|g| g.was_used("buildFile")).unwrap_or(false) {
            return;
        }
        let lang = language(&self.dir);
        let Some(b) = self.run.character.as_deref().and_then(|w| self.picks.get(w)).and_then(|p| p.slug.as_deref()).and_then(|s| self.builds.get(s)).cloned() else { return };
        let Some(game) = filter::folder() else { return };
        if buildfile::write(&game, &b, &lang).is_ok() {
            let name = buildfile::short_name(&b, &lang);
            let text = match lang.as_str() {
                "en" => format!("🎮 Also in the game: P → blue symbol top left → pick „{name}“."),
                "fr" => format!("🎮 Aussi en jeu : P → symbole bleu en haut à gauche → choisis « {name} »."),
                _ => format!("🎮 Auch im Spiel: P → blaues Symbol oben links → „{name}“ wählen."),
            };
            self.push_note(text, "build", 9_000, now);
        }
    }

    fn save_picks(&mut self) {
        // 2.3.1: what each tick stands for goes with it (keep.rs).
        self.settle_picks();
        let _ = crate::atomic_file::write(&self.dir.join(builds::FILE), serde_json::to_string_pretty(&self.picks).unwrap_or_default().as_bytes());
    }

    /// 2.4.0: the own builds behind loyd.gg's.
    pub fn attach_own(&mut self) {
        self.x.own.attach(&mut self.builds);
    }

    /// The window „Eigenes Build“.
    pub fn own_json(&self) -> serde_json::Value {
        self.x.own.json(self.picked_slug(), &language(&self.dir))
    }

    /// A pasted code: kept and picked at once. Not taken: what is picked stays as it is.
    pub fn own_add(&mut self, code: &str, class: Option<&str>) -> serde_json::Value {
        match self.x.own.add(code, class) {
            Ok(slug) => {
                self.x.own.save(&self.dir);
                self.attach_own();
                self.build_do("pick", &slug);
                crate::loyd::diag::line("poe2 builds: an own build taken");
                json!({ "ok": true, "slug": slug })
            }
            Err(no) => no.json(&language(&self.dir)),
        }
    }

    /// „Nehmen“, another stage, a new name, gone.
    pub fn own_do(&mut self, what: &str, slug: &str, arg: &str) {
        if self.x.own.own(slug).is_none() {
            return;
        }
        // The ticks know their steps before the build changes (keep.rs), then move along.
        self.settle_picks();
        let changed = match what {
            "use" => {
                self.build_do("pick", slug);
                return;
            }
            "stage" => arg.parse().is_ok_and(|n| self.x.own.set_stage(slug, n)),
            "name" => self.x.own.rename(slug, arg),
            "drop" => {
                for p in self.picks.values_mut() {
                    p.builds.remove(slug);
                    if p.slug.as_deref() == Some(slug) {
                        p.slug = None;
                        p.none = true;
                    }
                }
                self.x.own.drop(slug)
            }
            _ => false,
        };
        if !changed {
            return;
        }
        self.x.own.save(&self.dir);
        self.attach_own();
        self.save_picks();
        if what != "drop" && self.picked_slug() == Some(slug) {
            self.build_file_follows(crate::clock::now_ms());
        }
    }

    pub fn save_passives(&self) {
        let _ = crate::atomic_file::write(&self.dir.join(passives::FILE), serde_json::to_string(&self.passives).unwrap_or_default().as_bytes());
    }

    /// 2.2.0: the log's passive lines, per session (login to login, passives.rs): the points wait until a
    /// level up or death of a character (not a party member) in the same session says whose they are; a
    /// session that never says it counts for nobody. Read back at the start too (`live` false: no notes).
    pub fn passive_session(&mut self, e: &parser::Event, at: i64, live: bool) -> bool {
        match e {
            parser::Event::CharSelect => {
                self.x.pass_owner = None;
                self.x.pass_waiting.clear();
                false
            }
            parser::Event::LevelUp { name, .. } | parser::Event::Death { name } if !self.x.joined.contains(name) && !name.is_empty() => {
                if self.x.pass_owner.as_deref() == Some(name.as_str()) {
                    return false;
                }
                self.x.pass_owner = Some(name.clone());
                let waiting = std::mem::take(&mut self.x.pass_waiting);
                let mut changed = false;
                for (id, on, n) in waiting {
                    changed |= self.passive_seen(name, &id, on, &n, at, false);
                }
                changed
            }
            // 2.2.0l: an Ascendancy point of the playing character's own Ascendancy is its own in any session (its id
            // says which Ascendancy) – no need to wait for a level up or death.
            parser::Event::Passive { id, on, name }
                if self.run.character.is_some()
                    && self.x.pass_owner.as_ref().is_none_or(|o| Some(o) == self.run.character.as_ref())
                    && self.my_asc_key().is_some_and(|k| passives::of_asc(id, k)) =>
            {
                if let Some(d) = self.x.asc_during.as_mut() {
                    d.push((id.clone(), *on));
                }
                let who = self.run.character.clone().unwrap_or_default();
                self.passive_seen(&who, id, *on, name, at, live)
            }
            parser::Event::Passive { id, on, name } => match self.x.pass_owner.clone() {
                Some(who) => self.passive_seen(&who, id, *on, name, at, live),
                None => {
                    if self.x.pass_waiting.len() < 2_000 {
                        self.x.pass_waiting.push((id.clone(), *on, name.clone()));
                    }
                    false
                }
            },
            _ => false,
        }
    }

    /// 2.2.0l: the playing character's Ascendancy as the game's internal key ("Infernalistin" → "Witch1").
    pub fn my_asc_key(&self) -> Option<&'static str> {
        let en = builds::ascendancy_en(self.run.class.as_deref()?)?;
        buildfile::asc_internal_en(en)
    }

    /// 2.2.0l: the whole log's Ascendancy points of `who` (`scan`, read back in another thread) taken in, the words
    /// seen while it ran on top; the build's progress follows.
    pub fn asc_scanned(&mut self, who: &str, key: &str, scan: &passives::Seen) -> bool {
        let during = self.x.asc_during.take().unwrap_or_default();
        if self.run.character.as_deref() != Some(who) || self.my_asc_key() != Some(key) {
            return false;
        }
        let old = self.passives.get(who).cloned().unwrap_or_default();
        let new = passives::with_asc(old.clone(), key, scan, &during);
        if new == old {
            return false;
        }
        self.passives.insert(who.to_string(), new.clone());
        let build = self.picks.get(who).and_then(|p| p.slug.clone()).and_then(|s| self.builds.get(&s).cloned()).filter(|_| self.build_on());
        if let Some(b) = build {
            if self.picks.get_mut(who).and_then(builds::Pick::progress).is_some_and(|p| passives::refresh(&b, p, &new)) {
                self.save_picks();
            }
        }
        self.save_passives();
        true
    }

    /// 2.2.0 (Loyd: „Passivpunkt frei“ with „Fertigkeitspunkte: 0“): a passive point of `who` allocated or
    /// taken back – kept net, the build's next point moves on (or back), and live a point off the build's
    /// way is told (Settings: `passives::WARN_KEY`).
    pub fn passive_seen(&mut self, who: &str, id: &str, on: bool, name: &str, now: i64, live: bool) -> bool {
        let changed = self.passives.entry(who.to_string()).or_default().apply(id, on);
        let build = self.picks.get(who).and_then(|p| p.slug.clone()).and_then(|s| self.builds.get(&s).cloned()).filter(|_| self.build_on());
        if let Some(b) = build {
            let seen = self.passives.get(who).cloned().unwrap_or_default();
            let moved = self.picks.get_mut(who).and_then(builds::Pick::progress).is_some_and(|p| passives::refresh(&b, p, &seen));
            if moved {
                self.save_picks();
                if live {
                    self.build_flash = now + 3_000;
                }
            }
            if live && on && self.run.character.as_deref() == Some(who) && passives::is_point(id) && !passives::on_way(&b, id) && setting(&self.dir, passives::WARN_KEY).as_deref() != Some("false") {
                let lang = language(&self.dir);
                self.push_note(passives::off_way_note(name, &lang), "build", 8_000, now);
            }
        }
        if live && changed {
            self.save_passives();
        }
        changed
    }

    /// 2.2.0: 2.2.0i's wrong ticks undone once (its file `passives::OLD_FILE` there, the new one not yet).
    pub fn undo_old_passives(&mut self) {
        if self.dir.join(passives::FILE).exists() {
            return;
        }
        let old: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = read_json(&self.dir.join(passives::OLD_FILE));
        let mut changed = false;
        for (who, set) in &old {
            let Some(pick) = self.picks.get_mut(who) else { continue };
            for (slug, p) in pick.builds.iter_mut() {
                if let Some(b) = self.builds.get(slug) {
                    changed |= passives::undo_old(b, p, set);
                }
            }
        }
        if changed {
            crate::loyd::diag::line("poe2: 2.2.0i's passive ticks undone");
            self.save_picks();
        }
        self.save_passives();
    }

    /// A short note after the ones waiting (`ms` long).
    pub fn push_note(&mut self, text: String, kind: &'static str, ms: i64, now: i64) {
        if kind == "milestone" {
            if let Some(s) = self.session.as_mut() {
                s.milestones.push(text.clone());
            }
        }
        self.notes.retain(|(_, _, _, until)| *until > now);
        // 2.1.47 (a report from 2.1.45: "alle Fenster gehen nicht weg, werden immer mehr"): the notes over the
        // game never pile up – the same text not twice, and at most NOTES_WAITING wait; a new one then takes
        // the place of the oldest waiting one (live and answer notes are never dropped for an info note).
        if self.notes.iter().any(|n| n.0 == text) {
            return;
        }
        let waiting: Vec<usize> = (0..self.notes.len()).filter(|&i| self.notes[i].2 > now).collect();
        if waiting.len() >= NOTES_WAITING {
            match waiting.iter().copied().find(|&i| !matches!(self.notes[i].1, "live" | "reply" | "update")) {
                Some(i) => {
                    self.notes.remove(i);
                }
                None => return,
            }
            // The rest close up behind the one showing.
            let mut at = self.notes.iter().filter(|n| n.2 <= now).map(|n| n.3).max().unwrap_or(now);
            for n in self.notes.iter_mut().filter(|n| n.2 > now) {
                let len = n.3 - n.2;
                n.2 = at;
                n.3 = at + len;
                at = n.3;
            }
        }
        // 2.1.47: the live and the answer note come next – right after the one showing, the others wait.
        if matches!(kind, "live" | "reply" | "update") {
            let from = self.notes.iter().filter(|n| n.2 <= now).map(|n| n.3).max().unwrap_or(now).max(now);
            let at = self.notes.iter().position(|n| n.2 > now).unwrap_or(self.notes.len());
            for n in self.notes.iter_mut().skip(at) {
                n.2 += ms;
                n.3 += ms;
            }
            self.notes.insert(at, (text, kind, from, from + ms));
            return;
        }
        let mut from = self.notes.last().map_or(now, |(_, _, _, u)| (*u).max(now));
        // 2.1.50: in a new install's first hour one note after another, a few minutes apart.
        if lean::waits(kind) && lean::first_hour(setting(&self.dir, lean::FIRST_KEY).and_then(|v| v.parse().ok()), now) {
            from = lean::start_at(self.x.lean_last, from, now);
            self.x.lean_last = Some(from);
        }
        self.notes.push((text, kind, from, from + ms));
    }

    /// 2.1.47: the live note and the answer to a report, each once, in a safe moment (attention.rs).
    pub fn check_attention(&mut self, now: i64) {
        // 2.1.50 (Loyd's test: the answer note never came): only while its window can be seen –
        // the overlay hidden (F7, the knob) does not count, PoE2 away (the browser) does.
        if self.x.unseen {
            return;
        }
        let lang = language(&self.dir);
        let in_town = self.run.area_id.as_deref().is_some_and(is_town_id);
        let mode = setting(&self.dir, attention::LIVE_NOTE_KEY).filter(|m| attention::LIVE_MODES.contains(&m.as_str())).unwrap_or_else(|| "gross".into());
        let st = crate::loyd::live::status(&self.dir, now);
        let (live, test) = (st["live"].as_bool() == Some(true), st["test"].as_bool() == Some(true));
        // 2.1.50 (NACHTEST 10): not known (no net) is not "offline" – the waiting note stays.
        let known = if live { Some(true) } else if crate::loyd::live::known() { Some(false) } else { None };
        if self.x.attn.live_due_known(known, test, &mode, in_town, now) {
            self.push_note(attention::live_text(&lang).to_string(), "live", attention::LIVE_SHOWN_MS, now);
        }
        let reply = self.x.report_done.clone();
        // 2.1.50: once per answer (its words and state) – "Erledigt" after an answer shows again.
        let reply_key = reply.as_ref().map(|(n, a)| format!("{n}|{}", reports::seen_key(a, self.x.report_fixed)));
        if self.x.attn.reply_due(reply_key.as_deref(), in_town, now) {
            let answer = reply.map(|(_, a)| a).unwrap_or_default();
            self.push_note(attention::reply_text(&answer, self.x.report_fixed, &lang), "reply", attention::REPLY_SHOWN_MS, now);
        }
        // 2.1.48: "⬆️ Update X ist da – [Jetzt] [Später]", once per version; the example from Settings.
        self.x.attn.update_test(setting(&self.dir, attention::UPDATE_TEST_KEY));
        if self.x.attn.update_example && self.x.attn.safe(in_town, now) {
            self.x.attn.update_example = false;
            self.x.update_note = Some((crate::loyd::store::is_store(), true));
            self.push_note(attention::update_text(env!("CARGO_PKG_VERSION"), true, &lang), "update", attention::UPDATE_SHOWN_MS, now);
        }
        let found = crate::loyd::update::announce();
        let told = setting(&self.dir, attention::UPDATE_TOLD_KEY);
        if self.x.attn.update_due(found.as_ref().map(|(v, _)| v.as_str()), told.as_deref(), in_town, now) {
            if let Some((v, store)) = found {
                set_setting(attention::UPDATE_TOLD_KEY, &v);
                self.x.update_note = Some((store, false));
                self.push_note(attention::update_text(&v, false, &lang), "update", attention::UPDATE_SHOWN_MS, now);
            }
        }
    }

    /// 2.1.47: the kind of the note showing now (a live or answer note is clickable, with ×).
    pub fn note_kind_now(&self, now: i64) -> Option<&'static str> {
        // 2.3.1: the answer to a key press comes first (a few seconds).
        if self.x.item_off.shows(now) && !demo::on() {
            return Some("itemoff");
        }
        if !demo::on() && self.x.gear_setup.as_ref().is_some_and(|r| r.note(now, "de").is_some()) {
            return Some("setup");
        }
        if self.x.drop_until > now && !self.x.layout.dropped.is_empty() && !demo::on() {
            return Some("dropped");
        }
        // 2.3.1 (#45): „Wer spielt gerade?“, „Pausiert – weiter?“.
        if let Some(k) = self.who_note(now).filter(|_| !demo::on()) {
            return Some(k);
        }
        // Spieltest n: the hint „Truhe oder Händler offen?“ – first, until a key or its button.
        if panes::hint_now() && !demo::on() {
            return Some("pane");
        }
        if self.callout.as_ref().is_some_and(|(_, u)| *u > now) {
            return Some("warn");
        }
        self.notes.iter().find(|(_, _, from, until)| *from <= now && now < *until).map(|(_, k, _, _)| *k)
    }

    /// 2.1.47: × on a note (or a click that opened the stream): it goes now.
    pub fn close_note(&mut self, now: i64) {
        if let Some(i) = self.notes.iter().position(|(_, _, from, until)| *from <= now && now < *until) {
            let (_, _, _, until) = self.notes.remove(i);
            // The ones queued after it move up: the next starts now.
            let shift = until - now;
            for n in self.notes.iter_mut().filter(|n| n.2 >= until) {
                n.2 -= shift;
                n.3 -= shift;
            }
        }
    }

    /// Sounds (Settings): on, and how loud (0..100).
    pub fn sound_json(&self) -> serde_json::Value {
        let vol = setting(&self.dir, "loyd.soundVolume").and_then(|v| v.parse::<u32>().ok()).unwrap_or(35).min(100);
        json!({ "on": setting(&self.dir, "loyd.sound").as_deref() != Some("false"), "vol": vol })
    }

    /// The card's build part: the picker, "Keinen Build", or the next steps.
    pub fn build_json(&self, lang: &str) -> serde_json::Value {
        let v = self.build_json_inner(lang);
        if v.is_object() && crate::clock::now_ms() < self.build_flash {
            let mut v = v;
            v["flash"] = json!(true);
            return v;
        }
        v
    }

    fn build_json_inner(&self, lang: &str) -> serde_json::Value {
        // 2.1.52a (a player, 14.12. 18:28: „der Knopf funktioniert gar nicht“): the build window offers „Build wählen“
        // also while the character is not known yet (no level up in the log since the app started) – kept under
        // "" until it is named (`apply_event`), never a button that does nothing.
        // 2.3.1: nobody's build while it is asked who plays.
        if !self.build_on() || self.builds.builds.is_empty() || self.x.who.ask && self.run.character.is_none() {
            return serde_json::Value::Null;
        }
        let who_owned = self.run.character.clone().unwrap_or_default();
        let who = who_owned.as_str();
        let class = self.run.class.as_deref().unwrap_or("");
        let pick = self.picks.get(who);
        let chosen = pick.and_then(|p| p.slug.as_deref()).and_then(|s| self.builds.get(s));
        if self.build_picker || pick.is_none() {
            // A new Ascendancy name (1.0) of a class with a build chosen: that class.
            let known = builds::class_id(class).is_some() || class.is_empty();
            let class = if known { class.to_string() } else { chosen.map(|b| b.cls.clone()).unwrap_or_else(|| class.to_string()) };
            let mut v = self.builds.picker_json_with(&class, lang, self.picker_all);
            v["picking"] = json!(true);
            v["chosen"] = json!(chosen.map(|b| b.slug.clone()));
            return v;
        }
        match (pick, chosen) {
            (Some(p), Some(b)) => {
                let mut prog = p.builds.get(&b.slug).cloned().unwrap_or_default();
                // 2.2.0: the log's net points for this build, also for a build chosen after they were seen.
                if let Some(seen) = self.passives.get(who) {
                    passives::refresh(b, &mut prog, seen);
                }
                // 2.2.0 (Loyd: „Jetzt Aszendenz holen“ although the log said „(Infernalistin) hat Stufe 28
                // erreicht.“): the log names an Ascendancy – the first trial is done, also when that line came
                // before the app started or before the build was chosen.
                if self.asc_seen() {
                    prog.trials_done.insert(1);
                }
                let mut v = builds::card_json(&self.builds, b, &prog, self.run.level, self.run.act, lang);
                // 2.2.0: the level's points all seen spent in the log – no „Passivpunkt frei“.
                if !passives::may_be_free(self.passives.get(who), self.run.level) && v["node"].is_object() {
                    v["node"]["free"] = json!(false);
                }
                v["qr"] = json!(self.qr_url());
                // 2.4.0: an own build – what to know about it instead of loyd.gg's note; no window with loyd.gg's tree.
                if let Some(o) = self.x.own.own(&b.slug) {
                    v["own"] = json!(true);
                    v["note"] = json!(Some(o.notes(lang).join(" ")).filter(|n| !n.is_empty()));
                }
                // 2.1.53 (a report: a „Hunter“ with the Deadeye's bow build): a build of another class – said on the card.
                if let Some(mine) = self.run.class.as_deref().and_then(builds::class_id).filter(|c| *c != b.cls) {
                    v["otherClass"] = json!({ "build": buildfile::class_name(&b.cls, lang), "mine": buildfile::class_name(mine, lang) });
                }
                v
            }
            _ => json!({ "none": true }),
        }
    }

    /// 2.2.0: the log names the character's Ascendancy, not its base class ("(Infernalistin)").
    pub fn asc_seen(&self) -> bool {
        self.run.class.as_deref().is_some_and(builds::is_ascendancy)
    }

    /// A level up of the player's character: the build's note for it, a
    /// milestone at 10, 20, …, the Ascendancy when the log names it.
    pub fn note_level(&mut self, level: u32, class: &str, now: i64) {
        let lang = language(&self.dir);
        let Some(who) = self.run.character.clone() else { return };
        let build = self.picks.get(&who).and_then(|p| p.slug.clone()).and_then(|s| self.builds.get(&s).cloned()).filter(|_| self.build_on());
        // The log names the Ascendancy instead of the class: trial 1 done.
        let base = builds::is_base_class(class);
        if build.is_some() && !(base || class.is_empty()) {
            let new = self.picks.get_mut(&who).and_then(builds::Pick::progress).is_some_and(|p| p.trials_done.insert(1));
            if new {
                if let Some(s) = self.session.as_mut() {
                    s.asc = true;
                }
                // 2.1.46: with the node to take now ("✨ Aszendenz geholt! Nimm jetzt: Loyaler Höllenhund").
                let first = build.as_ref().and_then(|b| b.asc_steps.iter().find(|a| a.trial == 1)).map(|a| a.node.get(&lang).or(a.node.get("en")).unwrap_or("").to_string()).filter(|n| !n.is_empty());
                let text = match first {
                    Some(n) => format!("{} {} {n}", milestone(&lang, "asc", 0), match lang.as_str() { "en" => "Take now:", "fr" => "Prends maintenant :", _ => "Nimm jetzt:" }),
                    None => milestone(&lang, "asc", 0),
                };
                self.push_note(text, "milestone", 6_000, now);
            }
        }
        if let Some(b) = build {
            let bs = self.builds.clone();
            let mut note = None;
            let mut flash = false;
            if let Some(p) = self.picks.get_mut(&who).and_then(builds::Pick::progress) {
                let before = (b.next_nodes(p, level.saturating_sub(1)).first().map(|n| n.id.clone()), b.next_gems(p, level.saturating_sub(1)).first().map(|g| g.0));
                note = builds::level_up_note(&bs, &b, p, level, &lang);
                let after = (b.next_nodes(p, level).first().map(|n| n.id.clone()), b.next_gems(p, level).first().map(|g| g.0));
                flash = before != after || note.is_some();
            }
            if let Some(text) = note {
                self.notes.retain(|(_, k, _, _)| *k != "build");
                self.push_note(text, "build", 7_000, now);
            }
            if flash {
                self.build_flash = now + 3_000;
            }
            self.save_picks();
        }
        if level % 10 == 0 && level <= 100 {
            self.push_note(milestone(&lang, "level", level), "milestone", 3_000, now);
        }
    }

    /// The phone's view of the route on loyd.gg (QR code): phone mode, the
    /// class, where you are, the build (loyd.gg reads what it knows).
    pub fn qr_url(&self) -> String {
        let mut url = String::from("https://loyd.gg/poe2/route?handy=1");
        let enc = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).collect::<String>();
        let chosen = self.run.character.as_deref().and_then(|w| self.picks.get(w)).and_then(|p| p.slug.as_deref()).and_then(|s| self.builds.get(s));
        if let Some(c) = self.run.class.as_deref().and_then(builds::class_id).or(chosen.map(|b| b.cls.as_str())) {
            url.push_str(&format!("&klasse={c}"));
        }
        if let Some(a) = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref()) {
            url.push_str(&format!("&schritt={}", enc(&a.id)));
        }
        if let Some(slug) = self.run.character.as_deref().and_then(|w| self.picks.get(w)).and_then(|p| p.slug.as_deref()) {
            url.push_str(&format!("&build={}", enc(slug)));
        }
        url
    }

    /// 2.3.1: how the picked build is played, for its page in the main window (Null: no build, or none written).
    pub fn build_play(&self, lang: &str) -> serde_json::Value {
        self.picked_slug().and_then(|s| self.builds.get(s)).map_or(serde_json::Value::Null, |b| {
            let mut v = builds::play_json(b, lang);
            if v.is_object() {
                v["title"] = json!(b.title.get(lang));
            }
            v
        })
    }

    /// The card's build buttons: "pick" (a slug or "" = none), "tick" a
    /// step, "ahead" (Ich bin weiter), "picker" (open/close the list).
    pub fn build_do(&mut self, what: &str, arg: &str) {
        // 2.1.52: „Hattest du vorher …?“ – [Zurück zum alten Build] [Neuen behalten].
        if what == "restore" || what == "keepnew" {
            self.build_back_answer(what);
            return;
        }
        // 2.1.52a: no name yet – the pick is kept under "" and goes with the name (`apply_event`).
        let who = self.run.character.clone().unwrap_or_default();
        // 2.1.52a: „Build wählen“ pressed with the Build-Begleiter switched off – the player wants it: on.
        if (what == "picker" || what == "pick") && !self.build_on() {
            set_setting(builds::KEY, "true");
            self.x.build_on_now = true;
        }
        let level = self.run.level;
        let levels = self.build_fields.asc_levels.clone();
        let _ = levels;
        let current = self.picks.get(&who).and_then(|p| p.slug.clone()).and_then(|s| self.builds.get(&s).cloned());
        match what {
            "pick" => {
                // 2.1.53: a build of another class than the character's – picked, but said once (Ascendancy and tree
                // then do not fit; the card keeps a line about it).
                if let (Some(b), Some(mine)) = (self.builds.get(arg), self.run.class.as_deref().and_then(builds::class_id)) {
                    if b.cls != mine {
                        let lang = language(&self.dir);
                        let (bc, mc) = (buildfile::class_name(&b.cls, &lang), buildfile::class_name(mine, &lang));
                        let text = match lang.as_str() {
                            "en" => format!("⚠️ This build is for the {bc} – you play a {mc}. Its Ascendancy and passive way won’t fit."),
                            "fr" => format!("⚠️ Ce build est pour : {bc} – tu joues : {mc}. Son ascendance et son chemin passif ne vont pas."),
                            _ => format!("⚠️ Dieser Build ist für {bc} – du spielst {mc}. Aszendenz und Passivweg passen dann nicht."),
                        };
                        self.push_note(text, "build", 10_000, crate::clock::now_ms());
                    }
                }
                let bs = self.builds.clone();
                let pick = self.picks.entry(who).or_default();
                let found = bs.get(arg).is_some();
                match bs.get(arg) {
                    Some(b) => builds::picked(&bs, b, pick, level),
                    None => {
                        pick.slug = None;
                        pick.none = true;
                    }
                }
                self.build_picker = false;
                if found {
                    self.build_file_follows(crate::clock::now_ms());
                }
                // The loot filter follows the build (when it is installed).
                if filter::installed() {
                    if self.write_filter().is_some_and(|r| r["ok"] == true) {
                        let lang = language(&self.dir);
                        let text = match lang.as_str() {
                            "en" => "🧹 Loot filter updated for your build – reload it in the game (Options → Game → Item filter).",
                            "fr" => "🧹 Filtre mis à jour pour ton build – recharge-le en jeu (Options → Jeu → Filtre d’objets).",
                            _ => "🧹 Loot-Filter für deinen Build aktualisiert – im Spiel neu laden (Optionen → Spiel → Gegenstandsfilter).",
                        };
                        // Umbau 3 (Loyd: a big blue band in the middle over the game): a small note at the edge, gone in 5 s.
                        self.push_note(text.to_string(), "toast", 5_000, crate::clock::now_ms());
                    }
                }
            }
            "picker" => {
                self.build_picker = !self.build_picker;
                self.picker_all = false;
            }
            // 2.1.51: „Alle Klassen anzeigen“ / back to the recognised class.
            "pickall" => self.picker_all = !self.picker_all,
            "tick" => {
                if let (Some(b), Some(p)) = (current, self.picks.get_mut(&who).and_then(builds::Pick::progress)) {
                    builds::toggle(&b, p, arg, level);
                }
            }
            "ahead" => {
                if let (Some(b), Some(p)) = (current, self.picks.get_mut(&who).and_then(builds::Pick::progress)) {
                    builds::ahead(&b, p, level);
                }
            }
            // 2.1.47: "← Zurück" – the last point done is open again.
            "back" => {
                if let (Some(b), Some(p)) = (current, self.picks.get_mut(&who).and_then(builds::Pick::progress)) {
                    builds::back(&b, p, level);
                }
            }
            // 2.3.1: the same at the gems.
            "gemback" => {
                if let (Some(b), Some(p)) = (current, self.picks.get_mut(&who).and_then(builds::Pick::progress)) {
                    builds::gem_back(&b, p, level);
                }
            }
            _ => return,
        }
        self.save_picks();
    }

    /// Write the loot filter for the build now (our own file only); the
    /// result for the window that explains the next steps.
    pub fn write_filter(&mut self) -> Option<serde_json::Value> {
        let lang = language(&self.dir);
        let chosen = self.run.character.as_deref().and_then(|w| self.picks.get(w)).and_then(|p| p.slug.as_deref()).and_then(|s| self.builds.get(s)).cloned();
        let opts = filter::Opts {
            tier: filter::Tier::from(setting(&self.dir, filter::TIER_KEY).as_deref()),
            want: chosen.as_ref().map(|b| b.values.want.clone()).unwrap_or_default(),
            weapons: chosen.as_ref().map(|b| b.values.weapons.clone()).unwrap_or_default(),
            build: chosen.as_ref().and_then(|b| b.asc.get(&lang).map(str::to_string)),
            sounds: self.on(filter::SOUND_KEY),
            // 2.1.40: from the launch with the names of 1.0; plan B from loyd.gg (remote.rs).
            one_oh: filter::one_oh_at(crate::clock::now_ms()),
            simple: crate::loyd::remote::filter_simple(),
        };
        let name = opts.build.clone();
        let r = match filter::write(&opts) {
            Ok((path, simple)) => json!({ "ok": true, "path": path.display().to_string(), "build": name, "tier": opts.tier.key(), "sounds": opts.sounds, "simple": simple }),
            Err(e) => {
                crate::loyd::diag::line(&format!("poe2 filter: not written ({e})"));
                json!({ "ok": false, "error": e })
            }
        };
        crate::loyd::guide::with(|g| g.used("lootFilter"));
        self.x.filter_result = Some(r.clone());
        Some(r)
    }

    /// "🐞 Fehler melden": the form on loyd.gg with what helps to find the
    /// bug – game, app version, area id, level, build, language. No name.
    pub fn report_url(&mut self, version: &str) -> String {
        let enc = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
        let slug = self.run.character.as_deref().and_then(|w| self.picks.get(w)).and_then(|p| p.slug.clone()).unwrap_or_default();
        // 2.1.35: its own number, kept to ask loyd.gg later (before `sprache`, read last).
        let nr = reports::new_nr();
        reports::add(&mut self.x.reports, nr.clone());
        reports::save(&self.dir, &self.x.reports);
        format!(
            "{REPORT_URL}?spiel=poe2&version={}&gebiet={}&stufe={}&build={}&nr={nr}&sprache={}",
            enc(version),
            enc(self.run.area_id.as_deref().unwrap_or("")),
            self.run.level,
            enc(&slug),
            language(&self.dir)
        )
    }

    /// 2.1.51: what the report window shows and sends along (no name of anyone).
    pub fn report_info(&self, version: &str) -> serde_json::Value {
        // 2.1.52a (a report without a build): the build always – „keiner“ when none is picked (also before the
        // character has a name: its pick under "").
        let slug = self.picks.get(self.run.character.as_deref().unwrap_or("")).and_then(|p| p.slug.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "keiner".into());
        // 2.4.0: of an own build nothing goes along, not even its name.
        let slug = if ownbuild::is_own(&slug) { "eigenes".to_string() } else { slug };
        let build_name = self.builds.get(&slug).and_then(|b| b.title.get(&language(&self.dir)).map(str::to_string)).unwrap_or_default();
        let mode = self.x.layout.mode().unwrap_or_else(|| card_mode_from(setting(&self.dir, CARD_MODE_KEY).as_deref(), false));
        // 2.1.51b (TEST-51: „Ansicht: profi“): what the player chose – „Alles“ or „Einfach“ (or the card).
        let modus = report_mode(self.x.layout.is_lean(), &*mode);
        // 2.1.51b (TEST-51: only „G2_town“ arrived): the name one reads, with the id after it.
        let id = self.run.area_id.clone().unwrap_or_default();
        let lang = language(&self.dir);
        let shown = self.route.area(&id).and_then(|a| a.name.get(&lang).or_else(|| a.name.get("en")).map(str::to_string)).or_else(|| self.run.area_name.clone()).unwrap_or_default();
        json!({
            "spiel": "poe2",
            "version": version,
            "gebiet": report_area(&shown, &id),
            "gebietName": self.run.area_name.clone().unwrap_or_default(),
            "stufe": if self.run.level > 0 { self.run.level.to_string() } else { String::new() },
            // 2.1.53 (item-check reports): the class and the weapon kind – nothing more.
            "klasse": self.run.class.clone().unwrap_or_default(),
            "waffe": self.weapon_kind_now().unwrap_or_default(),
            "build": slug,
            "buildName": build_name,
            "modus": modus,
            "sprache": language(&self.dir),
        })
    }

    /// 2.1.51: a report sent from the window: its number kept, to ask loyd.gg for the answer.
    pub fn report_kept(&mut self, nr: String) {
        reports::add(&mut self.x.reports, nr);
        reports::save(&self.dir, &self.x.reports);
        self.changed();
    }

    /// 2.1.35: "✅ Deine Meldung wurde behoben" seen (× or "Neue Meldung"): that number goes.
    /// 2.1.50 (NACHTEST 9): an answer on an open report keeps its number – "Erledigt" later comes too.
    pub fn report_seen(&mut self) {
        let fixed = std::mem::take(&mut self.x.report_fixed);
        if let Some((nr, answer)) = self.x.report_done.take() {
            if fixed {
                self.x.reports.retain(|n| *n != nr);
            }
            self.x.report_seen.insert(nr, reports::seen_key(&answer, fixed));
            let kept = self.x.reports.clone();
            self.x.report_seen.retain(|n, _| kept.contains(n));
            reports::save(&self.dir, &self.x.reports);
            reports::save_seen(&self.dir, &self.x.report_seen);
        }
    }

    /// The build's page on loyd.gg (only there).
    pub fn build_url(&self) -> Option<String> {
        self.builds.get(self.picked_slug()?)?.url.clone()
    }

    /// 2.1.53: the kind of weapon in the main hand (the one kept in weapon set 1, else 2), else the build's first.
    pub fn weapon_kind_now(&self) -> Option<String> {
        let mine = self.x.worn.get(self.run.character.as_deref().unwrap_or(""));
        let kept = [1, 2].iter().find_map(|n| mine.and_then(|m| m.get(&format!("set{n}:main"))).and_then(|t| items::parse(t)).and_then(|i| i.weapon_kind().map(str::to_string)));
        kept.or_else(|| self.builds.get(self.picked_slug()?)?.values.weapons.iter().find_map(|w| items::weapon_kind_of(w)).map(str::to_string))
    }

    /// 2.1.53: the build picked for the character playing – before it has a name, the one kept under "".
    pub fn picked_slug(&self) -> Option<&str> {
        self.picks.get(self.run.character.as_deref().unwrap_or(""))?.slug.as_deref().filter(|s| self.builds.get(s).is_some())
    }

    /// 2.1.53 (Gikgantis: „Build wählen“ and the tile „Passivbaum“ did nothing): a button that needs a build when
    /// there is none (the character not known yet, none picked, the Build-Begleiter off) is never silent – the build
    /// list opens (the build box shown, the Begleiter on) with a clear note.
    pub fn need_build(&mut self) {
        let lang = language(&self.dir);
        // 2.4.0: an own build is picked – loyd.gg has no page for it (its tree shows the way: `tree_url_at`).
        if self.picked_slug().is_some_and(ownbuild::is_own) {
            let text = match lang.as_str() {
                "en" => "🧙 loyd.gg has no page for your own build – the way is in “Your build”.",
                "fr" => "🧙 loyd.gg n’a pas de page pour ton propre build – le chemin est dans « Ton build ».",
                _ => "🧙 Für dein eigenes Build hat loyd.gg keine Seite – der Weg steht in „Dein Build“.",
            };
            self.push_note(text.to_string(), "toast", 6_000, crate::clock::now_ms());
            return;
        }
        let was_off = !self.build_on();
        if was_off {
            set_setting(builds::KEY, "true");
            self.x.build_on_now = true;
        }
        self.build_picker = true;
        self.x.layout.set_on("build", true);
        self.x.layout.collapsed = false;
        self.x.layout.save(&self.dir);
        let text = match (lang.as_str(), was_off) {
            ("en", true) => "🧙 Build companion switched on – pick your build first.",
            ("en", false) => "🧙 Pick your build first – then this works.",
            ("fr", true) => "🧙 Compagnon de build activé – choisis d’abord ton build.",
            ("fr", false) => "🧙 Choisis d’abord ton build – ensuite ça marche.",
            (_, true) => "🧙 Build-Begleiter eingeschaltet – wähle zuerst deinen Build.",
            _ => "🧙 Wähle zuerst deinen Build – dann geht das.",
        };
        self.notes.retain(|n| n.1 != "build");
        self.push_note(text.to_string(), "build", 8_000, crate::clock::now_ms());
        self.changed();
    }

    /// An event for the area collector (any area line, also from the log
    /// before the start).
    pub fn collect(&mut self, e: &parser::Event, at: i64) {
        let new = match e {
            parser::Event::Area { id, level } => self.collector.note_area(id, *level, self.patterns.act_of(id), at),
            parser::Event::AreaName(n) => self.collector.note_name(n),
            _ => false,
        };
        self.collector_dirty |= new;
    }

    /// Keep what was collected, and the file for loyd.gg in Documents\loyd.gg.
    pub fn write_collected(&mut self, version: &str) -> Option<PathBuf> {
        self.collector_dirty = false;
        self.collector.save(&self.dir);
        match areas::write_export(&self.collector, &self.route, version) {
            Ok(p) => Some(p),
            Err(e) => {
                crate::loyd::diag::line(&format!("poe2 areas not written: {e}"));
                None
            }
        }
    }

    /// A route (loaded or new from loyd.gg): ticks under ids it renamed
    /// (`frueher`) carried over; its count compared with what it states.
    pub fn set_route(&mut self, r: route::Route, src: &'static str) {
        let moved = self.progress.carry_over(&r);
        if moved > 0 {
            crate::loyd::diag::line(&format!("poe2 progress: {moved} ticks carried over to new ids"));
            self.save_progress();
        }
        let counted = r.counted().len() as u64;
        if let Some(stated) = r.stated_total.filter(|t| *t != counted) {
            crate::loyd::diag::line(&format!("poe2 route: counting gives {counted}, the route states {stated} (route-fields.json counting)"));
        }
        self.route = r;
        self.route_source = src;
    }

    fn area_json(&self) -> serde_json::Value {
        let lang = language(&self.dir);
        let Some(id) = self.run.area_id.as_deref() else { return serde_json::Value::Null };
        let who = self.run.character.as_deref().unwrap_or("");
        let Some(a) = self.route.find(Some(id), self.run.area_name.as_deref()) else {
            // Not in the route: a map (endgame) shows its name and, when
            // bosses.json names the area (`gebiete`), the boss box.
            let boss_box = self.bosses.for_area(id, &lang);
            let map = maps::is_map(id);
            let name = self.run.area_name.clone().or_else(|| map.then(|| maps::pretty(id)));
            // A hideout: no "new area" note (2.1.31).
            let hideout = id.to_ascii_lowercase().contains("hideout");
            // 2.1.40: its act (an unknown area after act 4 is act 5–6: "Route für Akt 5–6 folgt").
            let act = self.patterns.act_of(id).map(|(n, cruel)| if cruel { 0 } else { n }).filter(|n| *n > 0).unwrap_or(self.run.act);
            // 2.1.47 (Loyd live: "Neues Gebiet – Daten kommen gleich." stayed for good in the Mastodon-Ödlande): an
            // area the route has no step for says so – and that the area guide has tips, when it has.
            let guide = name.as_deref().is_some_and(|n| self.x.sketches.find(None, &[n]).is_some());
            return json!({ "act": act, "id": id, "name": name, "known": false, "guide": guide, "map": map, "hideout": hideout, "town": is_town_id(id), "level": self.run.area_level, "boss": !boss_box.is_empty(), "bossBox": boss_box, "bossDeaths": self.x.boss_deaths.as_ref().filter(|(b, _)| b == id).map_or(0, |(_, n)| *n) });
        };
        let steps: Vec<_> = a.steps.iter().map(|s| json!({
            "id": s.id,
            "text": s.text.get(&lang),
            "done": self.progress.done(who, &s.id),
            "optional": s.optional,
            "asc": s.asc,
            // 2.1.36: ticked by the app once you are further on in the route
            // (`Progress::catch_up`); optional ones and rewards stay yours.
            "auto": !s.optional,
            "actBoss": s.act_boss,
            // 2.1.51: „wird geprüft“ (loyd.gg `pruefen`).
            "checking": s.checking,
            "reward": s.reward.as_ref().map(|r| json!({ "kind": r.kind, "permanent": r.permanent, "text": r.text.get(&lang), "checking": r.checking })),
        })).collect();
        json!({
            "id": id,
            "known": true,
            "name": a.name.get(&lang).map(str::to_string).or(self.run.area_name.clone()),
            "act": a.act,
            "level": a.level.unwrap_or(self.run.area_level),
            "boss": a.boss,
            "steps": steps,
            "next": a.next.get(&lang).map(str::to_string).or_else(|| {
                // `next` naming an area or an act: its name.
                let to = a.next_area.as_deref().and_then(|id| self.route.area(id))?;
                to.name.get(&lang).map(str::to_string)
            }),
            "nextAct": a.next_act,
            // 2.1.39 (TEST-37: "Gebietsstufe 15" and "9 Stufen unter dem Gebiet" in the Lichtfall camp – the
            // log gives towns a level too): a town or hideout by the route or by the game's id.
            "town": a.town || is_town_id(id),
            "hideout": id.to_ascii_lowercase().contains("hideout"),
            "actBoss": a.act_boss,
            "bossTips": a.boss_tips.iter().filter_map(|t| t.get(&lang)).collect::<Vec<_>>(),
            "rewards": a.rewards.iter().map(|r| json!({
                "id": r.id, "kind": r.kind, "permanent": r.permanent, "checking": r.checking,
                "text": r.text.get(&lang), "done": self.progress.done(who, &r.id),
            })).collect::<Vec<_>>(),
            "routeId": a.id,
            // A short way tip (route `weg`, 2.1.31), when loyd.gg has one.
            // 2.1.32: short on the card, the whole as its Mini-Info.
            "way": a.way.get(&lang).map(route::short_way).filter(|w| !w.is_empty()),
            "wayFull": a.way.get(&lang),
            // Died here (a boss area): the boss box opens with its tips.
            "bossDeaths": self.x.boss_deaths.as_ref().filter(|(id, _)| id == &a.id).map_or(0, |(_, n)| *n),
            // The boss box: the bosses of this area's steps (bosses.json).
            // Also by the ids the steps had before (`frueher`): the route may
            // get the game's real ids before bosses.json does, or after.
            "bossBox": self.boss_cards(a, &lang),
            // 2.1.36: the boss box also when the next area has one.
            "nextBoss": self.next_boss(a, &lang),
            // 2.1.46 (Loyd live, Lichtfall-Lager: only "mit Renly, Una und Finn sprechen" (done) while the game
            // already said "Findet den Eingang zum Düsteren Dickicht im Grelwald"): everything here done – the
            // first area of the route from this act on with a task still open, and that task.
            "upNext": self.up_next(who, a, &lang),
        })
    }

    /// 2.1.46: where the story goes on when nothing is left here (a town, or all done): the route's first
    /// area from this act on (not this one) with a task not optional and not done – its name and task.
    fn up_next(&self, who: &str, a: &route::Area, lang: &str) -> serde_json::Value {
        let open_here = a.steps.iter().any(|s| !s.optional && !self.progress.done(who, &s.id));
        if open_here {
            return json!(null);
        }
        let start = self.route.areas.iter().position(|x| x.id == a.id).unwrap_or(0);
        self.route.areas[start + 1..]
            .iter()
            .chain(self.route.areas[..start].iter().filter(|x| x.act >= a.act && a.act > 0))
            .filter(|x| x.act >= a.act && !x.town)
            .find_map(|x| {
                let s = x.steps.iter().find(|s| !s.optional && !self.progress.done(who, &s.id))?;
                Some(json!({ "area": x.name.get(lang).or(x.name.get("en")), "task": s.text.get(lang).or(s.text.get("en")) }))
            })
            .unwrap_or(json!(null))
    }

    /// The boss box of a route area. 2.4.0: whether a boss is optional says the route alone – bosses.json writes `false` for
    /// every boss it was told nothing about, and list and box never differ.
    fn boss_cards(&self, a: &route::Area, lang: &str) -> Vec<serde_json::Value> {
        let ids: Vec<&str> = a.steps.iter().flat_map(|s| std::iter::once(s.id.as_str()).chain(s.earlier.iter().map(String::as_str))).collect();
        let mut list = self.bosses.card_json(&ids, lang);
        for b in list.iter_mut() {
            let id = b["id"].as_str().unwrap_or("").to_string();
            if let Some(s) = a.steps.iter().find(|s| s.id == id || s.earlier.contains(&id)) {
                b["optional"] = json!(s.optional);
            }
        }
        list
    }

    /// 2.1.36: the next area on the route (its `next`, else the one after)
    /// when it has a boss: its name and boss box.
    fn next_boss(&self, a: &route::Area, lang: &str) -> serde_json::Value {
        let pos = self.route.areas.iter().position(|x| x.id == a.id);
        let next = a.next_area.as_deref().and_then(|id| self.route.area(id)).or_else(|| pos.and_then(|i| self.route.areas.get(i + 1)));
        let Some(n) = next.filter(|n| n.boss && n.id != a.id) else { return serde_json::Value::Null };
        let list = self.boss_cards(n, lang);
        if list.is_empty() {
            return serde_json::Value::Null;
        }
        json!({ "area": n.name.get(lang).unwrap_or(&n.id), "bosses": list })
    }

    /// The area changed: when the one left has a permanent reward not ticked
    /// for this character, warn ("don't miss"). `live` false only learns
    /// where you are (the log from before the start).
    pub fn note_area(&mut self, live: bool) {
        // Everything required before this area is done (TEST-14: "0 von 81"
        // in Ogham); never undone when going back.
        let ticked = if self.run.character.is_some() { self.catch_up() } else { 0 };
        if ticked > 0 {
            crate::loyd::diag::line("poe2 route: caught up to the current area");
            // 2.1.36: "✓ automatisch erkannt" on the card for a moment.
            if live {
                self.x.auto_tick = Some((ticked, crate::clock::now_ms()));
            }
        }
        let here = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref()).map(|a| a.id.clone());
        if here == self.last_route_area || (here.is_none() && self.run.area_name.is_none() && self.last_route_area.is_none()) {
            return;
        }
        let left = std::mem::replace(&mut self.last_route_area, here.clone());
        if !live || here.is_none() && self.run.area_name.is_none() && left.is_none() {
            return;
        }
        let Some(prev) = left.and_then(|id| self.route.area(&id).cloned()) else { return };
        if here.as_deref() == Some(prev.id.as_str()) {
            return;
        }
        let lang = language(&self.dir);
        let who = self.run.character.clone().unwrap_or_default();
        let missed: Vec<&str> = prev
            .rewards
            .iter()
            .filter(|r| r.permanent && !self.progress.done(&who, &r.id))
            .filter_map(|r| r.text.get(&lang))
            .collect();
        if !missed.is_empty() {
            crate::loyd::diag::line(&format!("poe2 don't miss: left {} with {} reward(s) not ticked", prev.id, missed.len()));
            self.miss_warning = Some(json!({ "area": prev.name.get(&lang).unwrap_or(&prev.id), "areaId": prev.id, "items": missed }));
        }
    }

    pub fn dismiss_warning(&mut self) {
        self.miss_warning = None;
    }

    /// 2.1.37: the characters played here (quest progress or a run kept), sorted.
    pub fn own_characters(&self) -> Vec<String> {
        let mut v: std::collections::BTreeSet<String> = self.progress.0.keys().filter(|k| !k.is_empty()).cloned().collect();
        v.extend(self.x.others.keys().cloned());
        v.extend(self.run.character.clone());
        v.into_iter().collect()
    }

    /// One new line of the log (live), as the game wrote it: who plays, where, level, deaths,
    /// notes. 2.1.43 (launch day): taken out of the watch loop to be tested with any line –
    /// unknown areas, other languages, a changed format, garbage: never a panic. Returns
    /// whether anything changed.
    pub fn take_line(&mut self, patterns: &Patterns, line: &str, now: i64) -> bool {
        let mut any = false;
        // The log's own time; any line (chat too) shows you play.
        let at = parser::line_time(line).filter(|t| (*t - now).abs() < 60 * 60_000).unwrap_or(now);
        // 2.3.1 (#45): not while a character picked by hand waits in town for its first fight area.
        if !self.x.unconfirmed {
            self.run.touch(at);
        }
        self.x.log_last = self.x.log_last.max(at);
        // A boss line: a short note when it announces something.
        if let Some((who, what)) = parser::message(line).and_then(callouts::speech) {
            self.note_callout(who, what, now);
        }
        // A line that looks like one the patterns should read (GGG
        // changed a text): counted by kind for the diagnosis log.
        if let Some(kind) = parser::unrecognised(patterns, line) {
            *self.x.unknown_lines.entry(kind).or_default() += 1;
        }
        // 2.1.37: a party member's name (never one of your characters).
        if let Some(n) = parser::message(line).and_then(parser::joined) {
            self.x.joined.insert(n.to_string());
        }
        // A buyer's whisper (Handels-Benachrichtigung).
        if let Some(r) = parser::message(line).and_then(|m| trade::parse(m, at)) {
            self.note_trade(r);
        }
        if let Some(e) = parser::parse_line(patterns, line) {
            self.collect(&e, at);
            any |= self.apply_event(&e, at, true);
            self.note_area(true);
            // The player's level up: the build's note.
            if let parser::Event::LevelUp { name, level, class } = &e {
                if self.run.character.as_deref() == Some(name.as_str()) {
                    self.note_level(*level, class, now);
                }
            }
            if self.map_event(&e, at) {
                self.save_maps();
            }
            if matches!(e, parser::Event::Area { .. } | parser::Event::LevelUp { .. }) {
                self.race_milestones(now);
            }
            match &e {
                parser::Event::Death { name } if self.run.character.as_deref() == Some(name.as_str()) => self.note_death(),
                parser::Event::Area { .. } => self.note_new_area(now),
                _ => {}
            }
            // 2.1.43: the beginner notes (a new area, a level up of yours).
            if matches!(e, parser::Event::Area { .. }) || matches!(&e, parser::Event::LevelUp { name, .. } if self.run.character.as_deref() == Some(name.as_str())) {
                self.beginner_notes(now);
            }
            if let Some(l) = parser::line_lang(patterns, line) {
                self.x.game_lang = Some(l);
            }
            self.note_session(&e);
        }
        any
    }

    /// 2.1.37: one event from the log, with who plays decided first. Returns
    /// whether the run changed.
    pub fn apply_event(&mut self, e: &parser::Event, at: i64, live: bool) -> bool {
        let unnamed = self.run.character.is_none();
        let mut changed = false;
        // 2.1.37b: the character selection hides the windows; an area brings them back.
        match e {
            parser::Event::CharSelect => {
                changed |= !self.x.in_menu;
                self.x.in_menu = true;
                self.x.after_select = true;
                // loyd-overlay: Spieltest o – at the login or the character selection no hint and no Ctrl look.
                panes::set_world(false);
                // Spieltest q: the game's windows are closed there (as with a new area).
                if live {
                    panes::new_area();
                    // 2.3.1 (#45): what was played until here stays where it was counted; the next login is a new question.
                    self.run.claim = None;
                }
                // 2.3.1: the notes of the one who played are not the next one's.
                self.drop_character_notes();
                if self.x.who.ask && self.run.character.is_none() {
                    self.drop_nobody();
                }
            }
            parser::Event::Area { id, level } => {
                // Spieltest j: the loading screen closes the game's windows.
                if live {
                    panes::new_area();
                }
                // Spieltest m: Ctrl asks for a look only in town and in the hideout.
                panes::set_calm(is_town_id(id));
                panes::set_world(true);
                changed |= self.x.in_menu;
                self.x.in_menu = false;
                // 2.1.37f: during the loading screen the pages load anew now and then.
                if live && reload_due(self.x.last_reload, at) {
                    if self.x.last_reload > 0 {
                        self.x.reload_seq += 1;
                        crate::loyd::diag::line("poe2: overlay pages load anew (loading screen)");
                    }
                    self.x.last_reload = at;
                }
                // 2.1.51 (TikTok: „erst Shadow, dann Duelist – nur das alte vom Shadow“): never silently the one before.
                let first_after_select = std::mem::take(&mut self.x.after_select);
                let fresh_start = *id == self.patterns.start.area && *level == self.patterns.start.area_level;
                // 2.3.1 (#45): the log names nobody at the login – asked, and until the answer counted for nobody.
                let open = first_after_select && self.who_open(id, fresh_start);
                if fresh_start {
                    self.x.who = who::Who::default();
                }
                if open {
                    crate::loyd::diag::line("poe2: somebody logged in – asked who plays");
                    self.who_nobody();
                    changed = true;
                }
                if first_after_select && (open || !fresh_start) {
                    self.who_login(open, at, live);
                    // The town's minutes count too – for whoever it turns out to be.
                    if open && live {
                        self.run.auto_start(at);
                    }
                }
                // 2.3.1 (#45): picked by hand and now in a fight area – it plays, its clock runs.
                if live && self.x.unconfirmed && !is_town_id(id) {
                    self.x.unconfirmed = false;
                    changed = true;
                }
            }
            // The character picked by hand shows in the log: its clock runs.
            parser::Event::LevelUp { name, .. } | parser::Event::Death { name } if self.run.character.as_deref() == Some(name.as_str()) => {
                self.who_known();
            }
            _ => {}
        }
        // 2.2.0: passive points and whose they are (per session).
        changed |= self.passive_session(e, at, live);
        match e {
            // One of your other characters levels up or dies: it is the one
            // played now (names are unique; a party member is never yours).
            parser::Event::LevelUp { name, .. } | parser::Event::Death { name }
                if self.run.character.as_deref() != Some(name.as_str()) && !self.x.joined.contains(name) && self.own_characters().contains(name) =>
            {
                // 2.3.1 (#45): it played since the login (or the pick) – the time counted since then is its own.
                self.change_to(Some(name), at);
                self.who_known();
                self.x.who.paused = self.run.paused_at.is_some();
                changed = true;
            }
            // 2.3.1: somebody unknown, while only the player's word says who plays.
            parser::Event::LevelUp { name, class, level } if live && !unnamed && self.run.claim.is_some() => self.who_heard(name, class, *level, at),
            // A party member while the new character has no name yet: not it.
            parser::Event::LevelUp { name, .. } if unnamed && self.x.joined.contains(name) => return false,
            // A new character's first area (the start area at its level) while
            // one with levels played: a fresh run without a name, named by its
            // first level up. Its quest progress starts at zero right away.
            parser::Event::Area { id, level }
                if self.run.character.is_some() && self.run.level >= 2 && *id == self.patterns.start.area && *level == self.patterns.start.area_level =>
            {
                self.switch_to(None);
                self.who_known();
                changed = true;
            }
            _ => {}
        }
        let patterns = self.patterns.clone();
        // A character picked by hand and not seen playing yet: where you are is
        // learned, its clock does not run (2.1.37b, TEST-29).
        let counts = live && !self.x.unconfirmed;
        changed |= self.run.apply(&patterns, e, at, counts);
        if let parser::Event::Area { id, .. } = e {
            changed |= self.fix_act(&patterns, id);
        }
        // 2.1.37d: how far each character got (its areas, by id or by name in any language).
        if matches!(e, parser::Event::Area { .. } | parser::Event::AreaName(_)) {
            if let Some(who) = self.run.character.clone() {
                if let Some(i) = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref()).and_then(|a| self.route.areas.iter().position(|x| x.id == a.id)) {
                    let f = self.x.furthest.entry(who).or_insert(i);
                    *f = (*f).max(i);
                }
            }
        }
        if unnamed && self.run.character.is_some() {
            self.who_known();
            self.adopt_nobody();
        }
        // The fresh run just got its name: what was ticked meanwhile is its own.
        if unnamed {
            if let Some(name) = self.run.character.clone() {
                if let Some(ticks) = self.progress.0.remove("") {
                    self.progress.0.entry(name.clone()).or_default().extend(ticks);
                    self.save_progress();
                }
                // 2.1.52a: and the build picked before the name was known.
                if let Some(p) = self.picks.remove("") {
                    if p.slug.is_some() && self.picks.get(&name).is_none_or(|q| q.slug.is_none()) {
                        self.picks.insert(name, p);
                    }
                    self.save_picks();
                }
            }
        }
        changed
    }

    /// 2.1.51c (Meldung 2, 2.1.46: „Der Timer zeigt Akt 4, ich bin erst in Akt 2 – Reset hilft nicht“): the
    /// act only rises, so one area of a later act that was not this character's (another character's lines
    /// read back from the log) kept it there for good. An act whose areas are far above the character's
    /// level (the route's lowest area level of that act more than `ACT_LEVEL_MARGIN` above it) cannot be
    /// its own: back to the act of the area it is in. Its times from then on count only from the next act.
    fn fix_act(&mut self, patterns: &Patterns, id: &str) -> bool {
        let Some((n, false)) = patterns.act_of(id) else { return false };
        let (act, level) = (self.run.act, self.run.level);
        if n >= act || act > run::CRUEL || level == 0 {
            return false;
        }
        let lowest = self.route.areas.iter().filter(|a| a.act == act).filter_map(|a| a.level).filter(|l| *l > 0).min();
        if !lowest.is_some_and(|l| l > level + ACT_LEVEL_MARGIN) {
            return false;
        }
        crate::loyd::diag::line(&format!("poe2 run: act {act} cannot be a level-{level} character's – back to act {n}"));
        self.run.act = n;
        self.run.cruel = false;
        self.run.splits.retain(|s| s.act < n);
        self.run.act_areas.retain(|a, _| *a <= n);
        self.run.measured_from = self.run.measured_from.max(n + 1);
        self.splits_seen = self.run.splits.len();
        self.dirty = true;
        true
    }

    /// 2.1.37: play `to` now (None: a new character, its name to come). The
    /// run played so far is kept for when that character plays again; the
    /// place you are in stays.
    pub fn switch_to(&mut self, to: Option<&str>) {
        let here = (self.run.area_id.clone(), self.run.area_name.clone(), self.run.area_level, self.run.area_at);
        let mut next = match to {
            Some(name) => self.x.others.remove(name).unwrap_or_else(|| Run { character: Some(name.to_string()), ..Default::default() }),
            None => Run::default(),
        };
        let mut old = std::mem::take(&mut self.run);
        old.idle();
        match old.character.clone() {
            Some(c) => {
                self.x.others.insert(c, old);
            }
            // A fresh run that was no new character after all: its ticks belong to the
            // character playing (2.1.37d: never thrown away).
            None => {
                if let (Some(name), Some(ticks)) = (to, self.progress.0.remove("")) {
                    self.progress.0.entry(name.to_string()).or_default().extend(ticks);
                    self.save_progress();
                }
            }
        }
        next.idle();
        // 2.1.37b: the place does not depend on the character (TEST-29: a switch by
        // hand left the area, the quest, the boss and the map empty).
        // 2.1.51c (TEST-51b): when it was entered stays too – the town's three minutes are the place's.
        (next.area_id, next.area_name, next.area_level, next.area_at) = here;
        self.run = next;
        self.splits_seen = self.run.splits.len();
        self.act_done = None;
        self.miss_warning = None;
        self.x.missed.clear();
        self.last_route_area = None;
        self.drop_character_notes();
        crate::loyd::diag::line(if to.is_some() { "poe2: another of your characters plays" } else { "poe2: a new character starts" });
        // 2.4.0: the one who plays now first – it is no longer among the others. The loop saves only every two seconds:
        // the app closed in between lost its run.
        self.save_run();
        if let Ok(text) = serde_json::to_string_pretty(&self.x.others) {
            let _ = crate::atomic_file::write(&self.file(OTHERS), text.as_bytes());
        }
        self.dirty = true;
    }

    /// 2.3.1 (Loyd, 26.12.: „Bald Aufstiegs-Prüfung: Akt 2“ over a character in act 1): what the notes say of the one who
    /// played – trials, levels, builds, best times, its gear – goes with it; one that never showed comes again when it plays.
    pub fn drop_character_notes(&mut self) {
        let now = crate::clock::now_ms();
        let ticks = oldticks::hint(&language(&self.dir));
        let told = std::mem::take(&mut self.x.told_now);
        let of_character = |n: &(String, &'static str, i64, i64)| match n.1 {
            "build" | "milestone" | "miss" => n.0 != ticks,
            "info" => n.0.starts_with("ℹ️") || told.iter().any(|(t, _)| *t == n.0),
            _ => false,
        };
        let gone: Vec<String> = self.notes.iter().filter(|n| of_character(n) && n.2 > now).map(|n| n.0.clone()).collect();
        self.notes.retain(|n| !of_character(n));
        let ids: Vec<String> = told.into_iter().filter(|(t, _)| gone.contains(t)).map(|(_, id)| id).collect();
        if !ids.is_empty() {
            let dir = self.dir.clone();
            let set = self.x.starthilfe.get_or_insert_with(|| starthilfe::load(&dir));
            set.retain(|id| !ids.contains(id));
            starthilfe::save(&dir, set);
        }
        self.callout = None;
        self.act_done = None;
        self.miss_warning = None;
        self.build_flash = 0;
        self.x.auto_tick = None;
        self.x.boss_deaths = None;
        self.x.gear_setup = None;
        self.x.level_warn = Default::default();
    }

    /// 2.1.37: whether a part window has something to show now. The boss only
    /// while a boss of the area you are in matters; the endgame only there;
    /// the quest and the area map only in the campaign.
    /// Umbau, Teil D: each overlay „Immer“ or „Nur wenn passend“ (parts::FIT) – only from Client.txt: the area (town,
    /// hideout, map), the endgame (maps done), the boss of the area.
    pub fn part_relevant(&self, part: &str) -> bool {
        if !self.x.layout.fits_only(part) {
            return true;
        }
        let endgame = self.x.maps.any(self.run.character.as_deref().unwrap_or("")) || crate::clock::now_ms() < self.x.example_until;
        let area = self.run.area_id.as_deref().unwrap_or("");
        let boss = part == "boss" && {
            let a = self.area_json();
            !endgame && a.is_object() && (a["boss"] == true || a["bossBox"].as_array().is_some_and(|b| !b.is_empty()) || a["bossTips"].as_array().is_some_and(|b| !b.is_empty()))
                || (a["map"] == true && a["bossBox"].as_array().is_some_and(|b| !b.is_empty()))
        };
        parts::fits(part, parts::Place { town: !area.is_empty() && is_town_id(area), map: maps::is_map(area), endgame, boss })
    }

    /// 2.1.37 Gebietskarte: the sketch of the area you are in (null outside an area).
    pub fn area_map_json(&self) -> serde_json::Value {
        if self.run.area_id.is_none() {
            return serde_json::Value::Null;
        }
        let lang = language(&self.dir);
        let here = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref());
        let mut names: Vec<&str> = self.run.area_name.as_deref().into_iter().collect();
        if let Some(a) = here {
            names.extend(a.name.0.get("en").map(String::as_str));
        }
        // 2.1.51: the drawings know the old ids – the route area's id first, then those it had before.
        let ids: Vec<&str> = here.map(|a| std::iter::once(a.id.as_str()).chain(a.earlier.iter().map(String::as_str)).collect()).unwrap_or_default();
        let found = self.x.sketches.find_ids(&ids, &names);
        // 2.1.37b Gebiets-Guide: the route's steps and permanent rewards, in the player's language.
        let reward_text = |r: &route::Reward| r.permanent.then(|| r.text.get(&lang).map(str::to_string)).flatten();
        let facts_of = |a: &route::Area| sketches::Facts {
            steps: a.steps.iter().filter_map(|st| Some((st.text.get(&lang)?.to_string(), st.optional, st.boss, st.reward.as_ref().and_then(reward_text)))).collect(),
            rewards: a.rewards.iter().filter_map(reward_text).collect(),
            town: a.town,
        };
        let side = |en: &str| {
            let r = self.route.areas.iter().find(|a| a.name.0.get("en").is_some_and(|n| n.replace('\x27', "’").eq_ignore_ascii_case(&en.replace('\x27', "’"))));
            sketches::Side {
                name: r.and_then(|a| a.name.get(&lang).map(str::to_string)).or_else(|| names::get(en, &lang).map(str::to_string)).unwrap_or_else(|| en.to_string()),
                needed: r.is_some_and(|a| a.steps.iter().any(|st| !st.optional)),
                reward: r.and_then(|a| a.rewards.iter().filter_map(reward_text).next().or_else(|| a.steps.iter().filter_map(|st| st.reward.as_ref().and_then(reward_text)).next())),
            }
        };
        if found.is_none() && here.is_none() && (maps::is_map(self.run.area_id.as_deref().unwrap_or("")) || self.x.maps.any(self.run.character.as_deref().unwrap_or(""))) {
            return serde_json::Value::Null;
        }
        let facts = here.map(facts_of);
        self.x.sketches.json(found, &lang, facts.as_ref(), &side)
    }

    /// 2.1.37 "↻ Neu starten": the current character's quest progress from zero.
    pub fn restart_progress(&mut self) {
        let who = self.run.character.clone().unwrap_or_default();
        self.progress.0.remove(&who);
        self.x.told.remove(&who);
        self.x.auto_tick = None;
        self.miss_warning = None;
        self.x.missed.clear();
        self.last_route_area = None;
        self.save_progress();
        crate::loyd::diag::line("poe2: quest progress restarted");
    }

    /// Tick or untick a step for the current character.
    pub fn check(&mut self, step: &str, on: bool) {
        let who = self.run.character.clone().unwrap_or_default();
        self.progress.set(&who, step, on);
        self.save_progress();
    }

    /// 2.1.37d: ticks kept without a character name (2.1.36 kept them so while the
    /// log had not named the character; or a new character that turned out to be
    /// none) go to the character playing now, when the log has named one.
    pub fn adopt_unnamed_ticks(&mut self) -> usize {
        let Some(who) = self.run.character.clone() else { return 0 };
        let Some(ticks) = self.progress.0.remove("") else { return 0 };
        let n = ticks.len();
        self.progress.0.entry(who).or_default().extend(ticks);
        if n > 0 {
            self.save_progress();
            crate::loyd::diag::line(&format!("poe2 route: {n} ticks without a name kept for the character playing"));
        }
        n
    }

    /// 2.1.37d: the campaign so far for the character playing now: everything required
    /// before the furthest area it entered in the log read (`furthest`).
    pub fn catch_up_furthest(&mut self) -> usize {
        let Some(who) = self.run.character.clone() else { return 0 };
        let Some(&i) = self.x.furthest.get(&who) else { return 0 };
        let Some(area) = self.route.areas.get(i).map(|a| a.id.clone()) else { return 0 };
        let n = self.progress.catch_up(&who, &self.route, &area);
        if n > 0 {
            self.save_progress();
            crate::loyd::diag::line(&format!("poe2 route: caught up from the log ({n} steps)"));
        }
        n
    }

    /// Started mid-campaign: everything before the current area done.
    pub fn catch_up(&mut self) -> usize {
        let Some(who) = self.run.character.clone() else { return 0 };
        let Some(area) = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref()).map(|a| a.id.clone()) else { return 0 };
        let n = self.progress.catch_up(&who, &self.route, &area);
        self.save_progress();
        n
    }

    fn save_progress(&self) {
        if let Ok(text) = serde_json::to_string_pretty(&self.progress) {
            let _ = crate::atomic_file::write(&self.file("poe2-progress.json"), text.as_bytes());
        }
    }

    /// The run of the one who plays.
    fn save_run(&self) {
        if let Ok(text) = serde_json::to_string_pretty(&self.run) {
            let _ = crate::atomic_file::write(&self.file("poe2-run.json"), text.as_bytes());
        }
    }

    fn save(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.save_run();
        self.best.version = run::BEST_VERSION;
        if let Ok(text) = serde_json::to_string_pretty(&self.best) {
            let _ = crate::atomic_file::write(&self.file("poe2-best.json"), text.as_bytes());
        }
    }

    fn changed(&mut self) {
        // An act just done: what to tell (before the best takes it in).
        if self.run.splits.len() > self.splits_seen {
            // 2.1.40: act 6 is the last (was the route's last act, 4: "Kampagne geschafft" after act 4).
            let last_act = self.route.last_act();
            if let Some(split) = self.run.splits.last().cloned() {
                // Rewards left behind: at every act's end (also a run measured
                // only in part, TEST-17 check).
                {
                    let lang = language(&self.dir);
                    self.act_missed(split.act, &lang, crate::clock::now_ms());
                }
                if let Some(done) = self.best.done(&self.run, split.act, last_act) {
                    if let Some(c) = done.campaign_ms {
                        self.best.note_campaign(c);
                    }
                    self.note_times(&done);
                    let now = crate::clock::now_ms();
                    let lang = language(&self.dir);
                    self.push_note(milestone(&lang, "act", if done.act > 10 { done.act - 10 } else { done.act }), "milestone", 3_000, now);
                    if done.new_best || done.campaign_new_best {
                        self.push_note(milestone(&lang, "best", 0), "milestone", 3_000, now);
                    }
                    // Umbau 2, Teil C (Loyd: „Du bist X Minuten vor/hinter deiner Bestzeit“): against the best before.
                    if let (Some(before), true) = (done.best_before, self.best_times_on()) {
                        let act = if done.act > 10 { done.act - 10 } else { done.act };
                        self.push_note(tools::best_line(&lang, act, done.ms - before), "milestone", 8_000, now);
                    }
                    if let Some(s) = self.session.as_mut() {
                        s.acts.push((done.act, done.ms, done.new_best));
                    }
                    self.act_hints(&done, &lang, now);
                    self.act_done = Some((done, now));
                    support::with(&self.dir, |s| s.success(now));
                }
            }
        }
        if self.run.splits.len() < self.splits_seen || self.run.splits.len() > self.splits_seen {
            self.splits_seen = self.run.splits.len();
        }
        if self.best.note(&self.run) {
            tracing::info!("loyd poe2: new best time");
        }
        self.dirty = true;
    }

    /// Each character's act times (`poe2-times.json`), only on this computer.
    fn note_times(&self, done: &run::ActDone) {
        let Some(who) = self.run.character.clone() else { return };
        let path = self.file("poe2-times.json");
        let mut all: serde_json::Map<String, serde_json::Value> = read_json(&path);
        let me = all.entry(who).or_insert_with(|| json!({ "class": self.run.class, "acts": {} }));
        me["acts"][done.act.to_string()] = json!(done.ms);
        if let Some(c) = done.campaign_ms {
            me["campaign"] = json!(c);
        }
        if let Ok(text) = serde_json::to_string_pretty(&all) {
            let _ = crate::atomic_file::write(&path, text.as_bytes());
        }
    }

    /// "Nicht verpassen" rewards of the areas before this one not ticked;
    /// None while the area is not in the route.
    fn missed_so_far(&self) -> Option<usize> {
        let who = self.run.character.as_deref().unwrap_or("");
        let here = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref())?;
        let at = self.route.areas.iter().position(|a| a.id == here.id)?;
        Some(route::missed_before(&self.route, &self.progress, who, at))
    }

    /// Best times on (Settings → Spiele → Path of Exile 2).
    fn best_times_on(&self) -> bool {
        setting(&self.dir, "loyd.poe2.bestTimes").as_deref() != Some("false")
    }

    /// The current act against the best: play time in it, the best act time,
    /// and how far ahead or behind at this point.
    /// How far into its act the area you are in is, 0..1: its place in the
    /// route's order of the act; an area the route doesn't know yet (a
    /// placeholder id, a name in another language) by its level within the
    /// act's levels. Never 1 (done is an act change or "Akt fertig").
    pub fn act_position(&self) -> Option<(u32, f64)> {
        let here = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref());
        let act = if self.run.act > 0 { self.run.act } else { here.map(|a| a.act)? };
        let areas: Vec<&route::Area> = self.route.areas.iter().filter(|a| a.act == act).collect();
        if areas.is_empty() {
            return None;
        }
        let share = if let Some(i) = here.filter(|a| a.act == act).and_then(|h| areas.iter().position(|a| a.id == h.id)) {
            (i + 1) as f64 / areas.len() as f64
        } else {
            let levels: Vec<u32> = areas.iter().filter(|a| !a.town).filter_map(|a| a.level).collect();
            let (lo, hi) = (*levels.iter().min()?, *levels.iter().max()?);
            let lvl = self.run.area_level;
            if lvl == 0 || hi <= lo {
                return None;
            }
            (lvl.saturating_sub(lo) + 1) as f64 / (hi - lo + 1) as f64
        };
        Some((act, share.clamp(0.02, 0.95)))
    }

    fn act_now_json(&self, now: i64) -> serde_json::Value {
        let partial = self.run.act_partial();
        if self.run.started_at.is_none() || self.run.act == 0 || (!self.best_times_on() && !partial) {
            return serde_json::Value::Null;
        }
        let act = self.run.act;
        let ms = self.run.act_elapsed(now);
        let here = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref()).map(|a| a.id.clone());
        let area = self.run.area_id.clone();
        let entered = area.as_ref().and_then(|a| self.run.act_areas.get(&act)?.get(a).copied());
        // The best run's marks use the log's area ids.
        let delta = self.best.delta(act, area.as_deref(), entered, ms);
        let _ = here;
        json!({
            "act": act,
            "ms": ms,
            "best": self.best.acts.get(&act).map(|b| b.ms).filter(|_| self.best_times_on()),
            "delta": delta.filter(|_| self.best_times_on() && !partial),
            // Started in this act: shown "incomplete, measured since …".
            "partial": partial,
            "since": self.run.measured_since,
        })
    }
}

/// Whose log it is, from the log written before the overlay started: the
/// name that levelled up most there (party members level up in it too).
/// 2.1.37f: how often at most the overlay pages load anew (at an area change).
pub const RELOAD_EVERY_MS: i64 = 30 * 60_000;

/// Whether the pages load anew at an area change at `now` (none yet: the clock starts).
pub fn reload_due(last: i64, now: i64) -> bool {
    // A measurement may ask for a shorter time (LOYD_RELOAD_MS, test runs only).
    let every = std::env::var("LOYD_RELOAD_MS").ok().and_then(|v| v.parse().ok()).filter(|v: &i64| *v >= 60_000).unwrap_or(RELOAD_EVERY_MS);
    last == 0 || now - last >= every
}

/// 2.1.37e: whether a change of the game (running or not) means the login: a game
/// started or ended while the app runs – not the app starting with the game already
/// there (then the log read at the start says where you are).
pub fn login_after_game_change(first_look: bool, running: bool) -> bool {
    !(first_look && running)
}

/// 2.1.37c: who plays now, as the log says.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    /// The newest level up of a name that is no party member.
    Char { name: String, class: String, level: u32 },
    Nothing,
}

/// The newest of `lines` (file order) that says who plays.
pub fn newest_own(patterns: &Patterns, lines: &[String], joined: &std::collections::BTreeSet<String>) -> Found {
    for l in lines.iter().rev() {
        match parser::parse_line(patterns, l) {
            Some(parser::Event::LevelUp { name, class, level }) if !joined.contains(&name) => return Found::Char { name, class, level },
            _ => {}
        }
    }
    Found::Nothing
}

/// Who plays, from the history read at the start; nothing there: further back in
/// pieces of 4 MB, at most 256 MB (only read).
pub fn who_plays(patterns: &Patterns, t: &tail::Tail, history: &[String]) -> Found {
    let joins = |lines: &[String], set: &mut std::collections::BTreeSet<String>| {
        for l in lines {
            if let Some(n) = parser::message(l).and_then(parser::joined) {
                set.insert(n.to_string());
            }
        }
    };
    let mut joined = std::collections::BTreeSet::new();
    joins(history, &mut joined);
    let found = newest_own(patterns, history, &joined);
    if found != Found::Nothing {
        return found;
    }
    let mut out = Found::Nothing;
    t.scan_back(HISTORY_BYTES, 4 * 1024 * 1024, 256 * 1024 * 1024, |piece| {
        joins(piece, &mut joined);
        out = newest_own(patterns, piece, &joined);
        out != Found::Nothing
    });
    out
}

pub fn own_name(events: &[parser::Event]) -> Option<String> {
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for e in events {
        if let parser::Event::LevelUp { name, .. } = e {
            *counts.entry(name.as_str()).or_default() += 1;
        }
    }
    counts.into_iter().max_by_key(|(n, c)| (*c, std::cmp::Reverse(*n))).map(|(n, _)| n.to_string())
}

/// The run kept. One from the old clock (no play time in it yet): its acts
/// so far were not measured as play time, so none of them can be a best time.
fn load_run(dir: &Path) -> run::Run {
    let text = std::fs::read_to_string(dir.join("poe2-run.json")).unwrap_or_default();
    let mut r: run::Run = serde_json::from_str(&text).unwrap_or_default();
    if migrate_run(&mut r, &text) {
        crate::loyd::diag::line(&format!("poe2 run from the old clock: acts before {} not counted for best times", r.measured_from));
    }
    r
}

/// A run saved by the old clock (no `activeMs`) still going: measured
/// from the next act on. True when changed.
pub fn migrate_run(r: &mut run::Run, text: &str) -> bool {
    let old = r.started_at.is_some() && !text.contains("\"activeMs\"");
    if old {
        r.measured_from = r.act + 1;
        r.last_at = None;
    }
    old
}

/// The best times kept; ones from before `BEST_VERSION` (the old clock, and
/// the impossible "0:04" from it) dropped once, with the times per character.
fn load_best(dir: &Path) -> run::Best {
    let best: run::Best = read_json(&dir.join("poe2-best.json"));
    if best.version >= run::BEST_VERSION {
        return best;
    }
    if dir.join("poe2-best.json").exists() {
        crate::loyd::diag::line("poe2 best times from the old clock dropped (once)");
        let _ = std::fs::remove_file(dir.join("poe2-times.json"));
    }
    let fresh = run::Best { version: run::BEST_VERSION, ..Default::default() };
    if let Ok(text) = serde_json::to_string_pretty(&fresh) {
        let _ = crate::atomic_file::write(&dir.join("poe2-best.json"), text.as_bytes());
    }
    fresh
}

/// How long the note "Akt 2 geschafft" stays on the card.
const ACT_DONE_SHOWN_MS: i64 = 12_000;

/// "Ordner auswählen": the player picks PoE2's folder (or its logs folder);
/// its Client.txt is kept as the one to read.
pub fn pick_log(dir: &Path) {
    use tauri::Manager;
    let Some(app) = APP.get() else { return };
    let Some(state) = STATE.get() else { return };
    let Some(owner) = app.get_webview_window(WINDOW_LABEL) else { return };
    let start = tail::find(None).and_then(|p| p.parent().map(|d| d.display().to_string()));
    let Some(picked) = crate::platform::screenshot::pick_folder(&owner, start.as_deref()) else { return };
    match tail::from_picked(Path::new(&picked)) {
        Some(file) => {
            let mut v: serde_json::Value = read_json::<Option<serde_json::Value>>(&dir.join("poe2-settings.json")).unwrap_or_else(|| json!({}));
            v["clientTxt"] = json!(file.display().to_string());
            let _ = crate::atomic_file::write(&dir.join("poe2-settings.json"), serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes());
            crate::loyd::diag::line("poe2 log: a folder was picked");
            let mut s = state.lock();
            s.x.log_repick = true;
            s.x.log_help = None;
        }
        None => {
            let lang = language(dir);
            let text = match lang.as_str() {
                "en" => "📁 No Client.txt in that folder – pick the “Path of Exile 2” folder or its “logs” folder.",
                "fr" => "📁 Pas de Client.txt dans ce dossier – choisis le dossier « Path of Exile 2 » ou son dossier « logs ».",
                _ => "📁 In dem Ordner ist keine Client.txt – wähle den Ordner „Path of Exile 2“ oder seinen Ordner „logs“.",
            };
            state.lock().push_note(text.to_string(), "info", 8_000, crate::clock::now_ms());
        }
    }
}

/// A game in exclusive full screen in front (Windows' own answer).
#[cfg(windows)]
fn exclusive_fullscreen() -> bool {
    use windows::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN)
}

#[cfg(not(windows))]
fn exclusive_fullscreen() -> bool {
    false
}

/// The note: title and how to change it.
pub fn fullscreen_text(lang: &str) -> (String, String) {
    let (t, x) = match lang {
        "en" => ("PoE2 is in full screen", "The card only shows when PoE2 runs in a window or windowed full screen: Esc → Options → Graphics → Display mode → “Windowed Fullscreen”."),
        "fr" => ("PoE2 est en plein écran", "La carte n’apparaît que si PoE2 tourne en fenêtre ou en plein écran fenêtré : Échap → Options → Graphismes → Mode d’affichage → « Plein écran fenêtré »."),
        _ => ("PoE2 läuft im Vollbild", "Die Karte ist nur sichtbar, wenn PoE2 im Fenster oder randlosen Vollbild läuft: Esc → Optionen → Grafik → Anzeigemodus → „Vollbild im Fenster“."),
    };
    (t.to_string(), x.to_string())
}


/// 2.1.34: the card's "❓ Anleitung" button (on unless "false"; × on the card, Settings).
pub const GUIDE_BTN_KEY: &str = "loyd.poe2.guideBtn";
/// 2.1.50: the item window's "Details ▾" open ("true") or folded (none: folded).
pub const ITEM_DETAILS_KEY: &str = "loyd.poe2.itemMore";

/// "Mehr" in the item window: folded, unless the player left it open. 2.3.1 (Loyd's game test: the window reached over the
/// flasks): folded for everyone at first (a new key), what decides stands above it.
pub fn details_open(kept: Option<&str>) -> bool {
    kept == Some("true")
}

/// 2.1.34 (TEST-24): the Client.txt read right now – the very file the route
/// follows (found by itself or picked); None while no file is read.
pub fn log_in_use(s: &Poe2) -> Option<String> {
    s.log_path.as_ref().map(|p| p.display().to_string())
}

/// 2.1.32: Settings → Über: the folder picker, "Meine Ausrüstung" (a new value each press).
pub const PICK_LOG_ASK_KEY: &str = "loyd.poe2.pickLogAsk";
pub const GEAR_OPEN_KEY: &str = "loyd.poe2.gearOpen";

/// Settings → Über: the Client.txt being read.
pub const LOG_SHOWN_KEY: &str = "loyd.poe2.logFile";

/// A setting from the app's settings.json.
pub(crate) fn setting(dir: &Path, key: &str) -> Option<String> {
    settings_now(dir).get(key).and_then(|x| x.as_str()).map(str::to_string)
}

/// settings.json, read again only when it changed (2.1.30: the pages ask many
/// times a second; reading and parsing it each time cost CPU).
fn settings_now(dir: &Path) -> serde_json::Value {
    static CACHE: parking_lot::Mutex<Option<(PathBuf, std::time::SystemTime, u64, serde_json::Value)>> = parking_lot::Mutex::new(None);
    let path = dir.join("settings.json");
    let meta = std::fs::metadata(&path).ok().map(|m| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len()));
    let mut c = CACHE.lock();
    if let (Some((p, t, n, v)), Some((mt, len))) = (c.as_ref(), meta) {
        if *p == path && *t == mt && *n == len {
            return v.clone();
        }
    }
    let v = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default();
    *c = meta.map(|(mt, len)| (path, mt, len, v.clone()));
    v
}

/// The app's language (Settings), for the page: de, en or fr.
pub(crate) fn language(dir: &Path) -> String {
    let lang = setting(dir, "dpsMeter.language").unwrap_or_else(|| "de".into());
    if ["de", "en", "fr"].contains(&lang.as_str()) { lang } else { "de".into() }
}

fn read_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// The patterns: a copy in the app's folder (`poe2-patterns.json`) replaces
/// the shipped ones, so a changed log can be followed without a new build.
/// 2.1.43 (launch day): then loyd.gg's copy (`poe2-patterns-loydgg.json`, data.rs) – a changed
/// Client.txt is followed within minutes, without an app update. A copy put there by hand wins.
fn load_patterns(dir: &Path) -> Patterns {
    for file in ["poe2-patterns.json", PATTERNS_LOYDGG] {
        let custom = dir.join(file);
        if let Ok(text) = std::fs::read_to_string(&custom) {
            match Patterns::parse(&text).ok().filter(patterns_usable) {
                Some(p) => return p,
                None => tracing::warn!("loyd poe2: {} unreadable or incomplete, not used", custom.display()),
            }
        }
    }
    Patterns::default_set()
}

/// 2.1.43: loyd.gg's line shapes, kept in the app's folder.
pub const PATTERNS_LOYDGG: &str = "poe2-patterns-loydgg.json";
/// 2.1.43: where loyd.gg serves them (like the route): loyd.gg, then its preview.
pub const PATTERNS_URLS: [&str; 2] = ["https://loyd.gg/data/poe2/patterns.json", "https://poe2-hub.loyd-gg.pages.dev/data/poe2/patterns.json"];

/// 2.1.43: line shapes good enough to follow the game: the area line with its id and level,
/// and a level up in at least one language – else the ones in use stay.
pub fn patterns_usable(p: &Patterns) -> bool {
    p.area.contains("{area}") && p.area.contains("{level}") && p.languages.values().any(|l| l.level_up.contains("{level}") && l.level_up.contains("{name}"))
}

/// A path to `Client.txt` set by hand (`poe2-settings.json`, `clientTxt`).
fn override_path(dir: &Path) -> Option<PathBuf> {
    let v: serde_json::Value = read_json::<Option<serde_json::Value>>(&dir.join("poe2-settings.json"))?;
    v.get("clientTxt").and_then(|x| x.as_str()).map(PathBuf::from)
}

/// Start the module: state, the page server, the log follower, hotkeys and
/// the overlay window (shown while the game runs).
pub fn start(app: tauri::AppHandle, dir: PathBuf) {
    let state = Arc::new(Mutex::new(Poe2 {
        run: load_run(&dir),
        collector: areas::Collector::load(&dir),
        collector_dirty: false,
        best: load_best(&dir),
        patterns: load_patterns(&dir),
        log_path: None,
        game_running: false,
        window_hidden: false,
        port: None,
        reset_guard: keys::ResetGuard::default(),
        buttons: Vec::new(),
        route: route::Route::default(),
        glossary: glossary::Glossary::load(&dir),
        bosses: bosses::Bosses::load(&dir, &bosses::Fields::load(&dir)),
        callouts: callouts::Callouts::load(&dir),
        builds: {
            let mut b = builds::Builds::load(&dir, &builds::Fields::load(&dir));
            ownstore::Shelf::load(&dir).attach(&mut b);
            b
        },
        build_fields: builds::Fields::load(&dir),
        picks: {
            let mut p: builds::Picks = read_json(&dir.join(builds::FILE));
            p.values_mut().for_each(builds::Pick::migrate);
            p
        },
        passives: read_json(&dir.join(passives::FILE)),
        notes: Vec::new(),
        build_flash: 0,
        session: None,
        build_picker: false,
        picker_all: false,
        callout: None,
        item_stats: items::Stats::load(&dir),
        item: None,
        item_seq: 0,
        x: Extra::load(&dir),
        route_source: "built-in",
        fields: route::Fields::load(&dir),
        progress: read_json(&dir.join("poe2-progress.json")),
        last_route_area: None,
        miss_warning: None,
        glossary_open: false,
        splits_seen: 0,
        act_done: None,
        // 2.3.0: down to 50 % (the arrangement makes it smaller where the screen has too little room, places.rs).
        scale: read_json::<Option<f64>>(&dir.join("poe2-scale.json")).unwrap_or(1.0).clamp(0.5, 1.6),
        window_op: Some(Arc::new({
            let app = app.clone();
            move |op| window_op(&app, op)
        })),
        dir: dir.clone(),
        dirty: false,
    }));
    let _ = DIR.set(dir.clone());
    let _ = APP.set(app.clone());
    migrate_card_look(&dir);
    // 2.1.51c: a build kept under a slug loyd.gg merged into another one moves to it.
    // 2.3.1: before that, once: what the ticks of 2.3.0 stand for (loyd.gg's builds changed on 26.12.2026).
    state.lock().rescue_picks();
    state.lock().carry_ways_once();
    state.lock().migrate_picks(crate::clock::now_ms());
    // 2.1.50: a new install's first start – only "Was jetzt?" and the item check.
    if crate::loyd::new_install() {
        lean::apply(&dir, crate::clock::now_ms());
    } else if setting(&dir, lean::BUILD_BACK_KEY).is_none() {
        // 2.1.53 (Gikgantis): the Build-Begleiter a lean start switched off, the windows shown since – on, once.
        let lay = state.lock().x.layout.is_lean();
        if lean::build_back_on(lay, setting(&dir, builds::KEY).as_deref(), setting(&dir, lean::FIRST_KEY).is_some()) {
            set_setting(builds::KEY, "true");
            crate::loyd::diag::line("poe2: Build-Begleiter on again (a lean start had switched it off)");
        }
        set_setting(lean::BUILD_BACK_KEY, "true");
    }
    // 2.3.1 (at least four players: „bei Strg+C kommt kein Fenster mehr“): the item check on again, once for everyone –
    // in the layout, in every profile and in the settings. Who switches it off after this keeps it off.
    if setting(&dir, itemback::DONE_KEY).is_none() {
        let mut profiles = parts::Profiles::load(&dir);
        let (lay, kept) = {
            let mut s = state.lock();
            let r = itemback::back_on(&mut s.x.layout, &mut profiles);
            if r.0 {
                s.x.layout.save(&dir);
            }
            r
        };
        if kept {
            profiles.save(&dir);
        }
        let set = setting(&dir, items::KEY).as_deref() == Some("false");
        if set {
            set_setting(items::KEY, "true");
        }
        if lay || kept || set {
            crate::loyd::diag::line(&format!("poe2: item check on again, once (layout {lay}, a profile {kept}, settings {set})"));
        }
        set_setting(itemback::DONE_KEY, "true");
    }
    let _ = OPEN_URL.set(Box::new(|url: &str| {
        if let Err(e) = tauri_plugin_opener::open_url(url, None::<&str>) {
            crate::loyd::diag::line(&format!("guide not opened: {e}"));
        }
    }));
    let _ = STATE.set(state.clone());
    {
        // Acts done before this start: told about already.
        let mut s = state.lock();
        s.splits_seen = s.run.splits.len();
    }
    {
        let mut s = state.lock();
        let (r, src) = route::Route::load(&dir, &s.fields);
        s.set_route(r, src);
    }
    // The route from loyd.gg, in the background; the copy kept or built in
    // serves meanwhile and when offline. `LOYD_NO_DOWNLOAD` set (tests in
    // the real program, e.g. a test route with G1_15): the kept copy only.
    if std::env::var_os("LOYD_NO_DOWNLOAD").is_none() {
        let (state, dir) = (state.clone(), dir.clone());
        // loyd.gg's data (data.rs): checked and taken only when it reads well.
        std::thread::Builder::new().name("loyd-poe2-data".into()).spawn(move || {
            data::refresh(&state, &dir);
        }).ok();
    }
    let port = server::start(state.clone());
    state.lock().port = port;
    if let Some(port) = port {
        // 2.2.0: the settings window is a page of this server too.
        crate::loyd::settings::init(&app, port);
        let scale = state.lock().scale;
        create_window(&app, port, &dir, scale);
        create_callout_window(&app, port);
        create_item_window(&app, port);
        wins::create_trade_window(&app, port);
        let panel_app = app.clone();
        let _ = crate::loyd::guide::PANEL.set(Box::new(move |p| panel(&panel_app, port, p)));
        let features_app = app.clone();
        let features_dir = dir.clone();
        let _ = crate::loyd::guide::FEATURES_WINDOW.set(Box::new(move |g| features_window(&features_app, port, &features_dir, g)));
    }
    #[cfg(windows)]
    {
        let (app, state) = (app.clone(), state.clone());
        std::thread::Builder::new().name("loyd-poe2-items".into()).spawn(move || item_watch(app, state)).ok();
    }
    // Which game's view shows, and the start page (same server).
    crate::loyd::games::start(app.clone(), dir.clone(), port);
    // 2.1.43: the test version started with `--vorfuehrung`: the beginner notes shown without the game.
    if is_test_dir(&dir) && std::env::args().any(|a| a == starthilfe::DEMO_ARG) {
        let state = state.clone();
        std::thread::Builder::new()
            .name("loyd-poe2-vorfuehrung".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(8));
                let (pats, trials, dir) = {
                    let s = state.lock();
                    (s.patterns.clone(), s.builds.trials.clone(), s.dir.clone())
                };
                let lang = language(&dir);
                let on = |k: &str| setting(&dir, k).as_deref() != Some("false");
                starthilfe::play_demo(&pats, &trials, &on, &lang, &|s| std::thread::sleep(Duration::from_secs(s)), &mut |t| {
                    let mut s = state.lock();
                    s.push_note(t.to_string(), "info", 9_000, crate::clock::now_ms());
                    s.changed();
                });
            })
            .ok();
    }
    // Keys: none until PoE2 runs (`follow`).
    {
        let (app, state) = (app.clone(), state.clone());
        std::thread::Builder::new().name("loyd-poe2-hover".into()).spawn(move || hover(app, state)).ok();
    }
    // The log reader; should it ever fail on something unforeseen, it starts
    // again (a launch-day line must never stop the card).
    std::thread::Builder::new()
        .name("loyd-poe2".into())
        .spawn(move || loop {
            let (a, s, d) = (app.clone(), state.clone(), dir.clone());
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || follow(a, s, d)));
            if r.is_err() {
                crate::loyd::diag::line("poe2: the log reader stopped on an error – started again");
            }
            std::thread::sleep(Duration::from_secs(2));
        })
        .ok();
}

/// What the page can ask of its window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowOp {
    Drag,
    Focus,
    /// Keyboard back to the game: after the search box closes or a button
    /// was clicked, so the game never seems to hang.
    GameFocus,
    Scale(f64),
    /// The item window: moved with the pointer, closed, or sized to its
    /// content (CSS px high).
    ItemDrag,
    ItemClose,
    ItemHeight(f64),
    /// The card's height as its content needs (CSS px, before the scale).
    CardHeight(f64),
    /// 2.1.26: the tree window ("open" with the url in the state, "drag",
    /// "resize", "close"); the trade window's height.
    Tree(&'static str),
    TradeHeight(f64),
    TradeDrag,
    /// 2.1.37 Baukasten: a part window's height, moved with the pointer; the
    /// menu ("menu"), all back home ("reset").
    PartSize(&'static str, f64),
    PartDrag(&'static str),
    /// Umbau 2: moved by its handle outside the edit mode.
    PartFree(&'static str),
    /// 2.1.41: a part's height pulled at its corner.
    /// Umbau 2: "both" (the corner), "w" (the right edge), "h" (the bottom edge).
    PartResize(&'static str, &'static str),
    Parts(&'static str),
    /// Umbau: one overlay back home (its ↺).
    PartReset(&'static str),
}

/// 2.1.37: the part used last (its window is where other windows open beside).
pub static LAST_PART: Mutex<Option<&'static str>> = Mutex::new(None);

fn window_op(app: &tauri::AppHandle, op: WindowOp) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(WINDOW_LABEL) else { return };
    match op {
        WindowOp::Drag => {
            // Our own drag: the window follows the pointer while the left
            // button is held (Tauri's start_dragging did nothing from here,
            // TEST-3), then the place is kept.
            let w = w.clone();
            std::thread::spawn(move || drag_follow(&w, Some("poe2-window.json")));
        }
        WindowOp::Focus => {
            let _ = w.show();
            let _ = w.set_ignore_cursor_events(false);
            let _ = w.set_focus();
        }
        // 2.1.33: nothing at once – the watcher gives the keyboard back once
        // the mouse leaves our windows (`give_back`); making the card let
        // clicks through here left it dead for the next click (TEST-24).
        WindowOp::GameFocus => {}
        WindowOp::Scale(scale) => {
            let _ = w.set_size(tauri::LogicalSize::new(WINDOW_SIZE.0 * scale, WINDOW_SIZE.1 * scale));
        }
        WindowOp::ItemDrag | WindowOp::ItemClose | WindowOp::ItemHeight(_) => item_op(app, op),
        WindowOp::Tree("open") => {
            if let Some(state) = STATE.get() {
                let url = state.lock().x.tree_url.clone();
                wins::tree_open(app, state, url.as_deref());
            }
        }
        WindowOp::Tree(o) => wins::tree_op(app, o),
        WindowOp::TradeHeight(h) => wins::trade_height(app, h),
        WindowOp::TradeDrag => wins::trade_drag(app),
        WindowOp::PartSize(p, h) => {
            // 2.1.41: moved by hand with its own height (pulled, Kompakt): that height.
            let (scale, slot, fixed) = STATE
                .get()
                .map(|s| {
                    let s = s.lock();
                    let need = s.x.part_need.get(p).copied().unwrap_or(h);
                    (s.scale, s.x.part_max.get(p).copied(), s.x.layout.own_height(p, need, s.scale))
                })
                .unwrap_or((1.0, None, None));
            parts::size(app, p, h, scale, slot, fixed);
            if let Some(state) = STATE.get() {
                parts::relayout(app, state);
            }
        }
        WindowOp::PartDrag(p) => {
            if let Some(state) = STATE.get() {
                parts::drag(app, state, p, false);
            }
        }
        WindowOp::PartFree(p) => {
            if let Some(state) = STATE.get() {
                parts::drag(app, state, p, true);
            }
        }
        WindowOp::PartResize(p, axis) => {
            if let Some(state) = STATE.get() {
                parts::resize(app, state, p, axis);
            }
        }
        // Umbau 2: the main window's editor moved or resized one – the others keep their place.
        WindowOp::Parts("freeze") => {
            if let Some(state) = STATE.get() {
                parts::freeze_now(app, state);
            }
        }
        WindowOp::Parts("relayout") => {
            if let Some(state) = STATE.get() {
                parts::relayout(app, state);
            }
        }
        WindowOp::Parts("reset") => {
            if let Some(state) = STATE.get() {
                parts::reset(app, state);
            }
        }
        WindowOp::PartReset(p) => {
            if let Some(state) = STATE.get() {
                parts::reset_one(app, state, p);
            }
        }
        WindowOp::Parts("places") => {
            if let Some(state) = STATE.get() {
                parts::apply_places(app, state);
            }
        }
        // Umbau: the knob's ⚙ / right click opens the overlay library (the old menu stays at mode=layout).
        // Spieltest k: and closes it again, as „Fertig“.
        WindowOp::Parts(_) => {
            if controls_open() {
                controls_done(app);
            } else if let Some(open) = crate::loyd::guide::PANEL.get() {
                open(Some("/control"));
            }
        }
        WindowOp::CardHeight(h) => {
            let scale = STATE.get().map(|s| s.lock().scale).unwrap_or(1.0);
            // Never taller than the screen (1366×768, 150 %: the card ran off the bottom).
            // 2.1.37e: its height changes seldom (steady_height – the WebView2 resize leak).
            let f = w.scale_factor().unwrap_or(1.0).max(0.5);
            let now = w.outer_size().map(|z| z.height as f64 / f).unwrap_or(0.0);
            let want = steady_height(now, card_height(h)).min(max_height(&w));
            if (want - now).abs() > 1.0 {
                let _ = w.set_size(tauri::LogicalSize::new(WINDOW_SIZE.0 * scale, want));
            }
        }
    }
}

/// 2.1.37e (45-minute measurement: +2.6 MB a minute in the WebView2 renderer, +1.4 in
/// its browser process; found: each resize of a see-through WebView2 window leaves
/// memory behind – +10.6 MB a minute with a resize every second, +2.0 without): a
/// window's height changes seldom. Taller when the content needs it (in steps of
/// 40 px), shorter only when it is clearly too tall (more than 120 px); the rest
/// stays see-through and lets clicks through as before.
pub fn steady_height(current: f64, want: f64) -> f64 {
    let step = |h: f64| (h / 40.0).ceil() * 40.0;
    if want > current + 0.5 || want < current - 120.0 { step(want) } else { current }
}

/// 2.1.33: the card takes or lets through the mouse. A change, or once a
/// second whatever happened in between (TEST-24: after each click the card
/// was left letting clicks through while the mouse stayed on it).
pub fn ignore_update(over: bool, taking: bool, since_apply_ms: u64) -> Option<bool> {
    (over != taking || since_apply_ms >= 1_000).then_some(!over)
}

/// 2.1.34 (TEST-24): windows opened from the card ("Was kann die App?", Such-Texte,
/// Meine Ausrüstung, Karte anpassen …) keep the keyboard: passing over the game on
/// the way to them must not send them away. Only ×, Esc or a real click into
/// the game closes them. The card and the item window give it back on leaving.
pub fn gives_back_on_leave(label: &str) -> bool {
    label == WINDOW_LABEL || label == ITEM_LABEL || parts::part_of(label).is_some()
}

/// 2.1.34: a window opened from the card, right beside it (no gap) on the side
/// with more room, within the screen. All in screen pixels: the card's visible
/// rectangle, the window's size, the screen.
pub fn beside(card: (i32, i32, i32, i32), size: (i32, i32), screen: (i32, i32, i32, i32)) -> (i32, i32) {
    let (cx, cy, cw, _) = card;
    let (w, h) = size;
    let (sx, sy, sw, sh) = screen;
    let right = sx + sw - (cx + cw);
    let left = cx - sx;
    let x = if right >= w || right >= left { cx + cw } else { cx - w };
    (x.clamp(sx, (sx + sw - w).max(sx)), cy.clamp(sy, (sy + sh - h).max(sy)))
}

/// Put `w` beside the card when the card shows.
fn place_beside_card(app: &tauri::AppHandle, w: &tauri::WebviewWindow) {
    use tauri::Manager;
    let Some(card) = app.get_webview_window(WINDOW_LABEL).filter(|c| c.is_visible().unwrap_or(false)) else {
        // 2.1.37 Baukasten: beside the part window used last (or the knob).
        let last = *LAST_PART.lock();
        if let (Some(rect), Ok(size), Some(m)) = (parts::anchor_rect(app, last), w.outer_size(), w.current_monitor().ok().flatten().or_else(|| w.primary_monitor().ok().flatten())) {
            let screen = (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32);
            let (x, y) = beside(rect, (size.width as i32, size.height as i32), screen);
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
        return;
    };
    let (Ok(p), Ok(size), Ok(f), Ok(cs)) = (card.outer_position(), w.outer_size(), card.scale_factor(), card.outer_size()) else { return };
    // The card's zoom from its own window width – never the module's state:
    // this runs while the server holds it (2.1.34: taking it here hung the card).
    let scale = (cs.width as f64 / (WINDOW_SIZE.0 * f)).clamp(0.5, 2.0);
    // The card itself: 6 px margin, 300 px wide plus its border, zoomed.
    let px = |v: f64| (v * scale * f).round() as i32;
    let rect = (p.x + px(6.0), p.y + px(6.0), px(302.0), px(200.0));
    let Some(m) = card.current_monitor().ok().flatten() else { return };
    let screen = (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32);
    let (x, y) = beside(rect, (size.width as i32, size.height as i32), screen);
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
}

/// The game came to the front right after a window from the card had it: a
/// click into the game (or Alt-Tab to it) – that window closes.
pub fn closes_on_game_click(panel_was_front: bool, game_front_now: bool) -> bool {
    panel_was_front && game_front_now
}

/// When the panel was last opened (its first size comes right after: placed again then).
static PANEL_OPENED: Mutex<Option<Instant>> = Mutex::new(None);

/// 2.1.33: the keyboard back to the game – only once the mouse has left our
/// windows (card, item window, panel, overview) while one of them has it,
/// and not while the term search waits for typing. Any number of clicks,
/// drags and folds in a row stay with the overlay (TEST-24).
pub fn give_back(front_is_ours: bool, mouse_on_ours: bool, typing: bool) -> bool {
    front_is_ours && !mouse_on_ours && !typing
}

/// Clicks pass through the overlay to the game, except on the card: while
/// the pointer is over it the window takes clicks (and the mouse wheel).
#[cfg(windows)]
fn hover(app: tauri::AppHandle, state: Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow};
    // 2.1.37: the card and each part window (Baukasten) the same way – each
    // takes the mouse only over its own places, each on its own clock.
    let mut taking: std::collections::HashMap<String, (bool, Instant)> = std::collections::HashMap::new();
    let mut was_panel_front = false;
    let mut last_place: Option<(i32, i32)> = None;
    // 2.1.37: where each part window is, asked again only every 400 ms (it moves only
    // while dragged); the card as before, every round.
    let mut wpos: std::collections::HashMap<String, (tauri::PhysicalPosition<i32>, Instant)> = std::collections::HashMap::new();
    loop {
        // The card and the part windows that show now (as `parts::sync` set them).
        let overlay_labels: Vec<String> = std::iter::once(WINDOW_LABEL.to_string()).chain(parts::shown_labels()).collect();
        taking.retain(|l, _| overlay_labels.contains(l));
        wpos.retain(|l, _| overlay_labels.contains(l));
        std::thread::sleep(Duration::from_millis(60));
        let (rects, part_rects, typing) = {
            let s = state.lock();
            (s.buttons.clone(), s.x.rects.clone(), s.glossary_open)
        };
        let mut p = POINT::default();
        let cursor = unsafe { GetCursorPos(&mut p) }.is_ok();
        let mut on_ours = false;
        let mut shown: Vec<&str> = Vec::new();
        for label in &overlay_labels {
            let Some(w) = app.get_webview_window(label) else { continue };
            let entry = taking.entry(label.clone()).or_insert((false, Instant::now()));
            if label == WINDOW_LABEL && !w.is_visible().unwrap_or(false) {
                // Shown again later: it starts letting clicks through (`show_window`, `parts::sync`).
                entry.0 = false;
                continue;
            }
            shown.push(label);
            let mut over = false;
            let places: &[(i32, i32, i32, i32)] = if label == WINDOW_LABEL { &rects } else { part_rects.get(label).map_or(&[], |v| v.as_slice()) };
            let pos = if label == WINDOW_LABEL {
                w.inner_position().ok()
            } else {
                match wpos.get(label) {
                    Some((at, when)) if when.elapsed() < Duration::from_millis(400) => Some(*at),
                    _ => w.inner_position().ok().inspect(|at| {
                        wpos.insert(label.clone(), (*at, Instant::now()));
                    }),
                }
            };
            if let (true, Some(pos)) = (cursor, pos) {
                let (cx, cy) = (p.x - pos.x, p.y - pos.y);
                over = places.iter().any(|&(x, y, bw, bh)| cx >= x && cx < x + bw && cy >= y && cy < y + bh);
            }
            // Where the card was moved to, kept for the next start.
            if label == WINDOW_LABEL && !over {
                if let Ok(outer) = w.outer_position() {
                    let place = (outer.x, outer.y);
                    if last_place != Some(place) {
                        if last_place.is_some() {
                            let _ = crate::atomic_file::write(&state.lock().dir_path().join("poe2-window.json"), format!("[{},{}]", place.0, place.1).as_bytes());
                        }
                        last_place = Some(place);
                    }
                }
            }
            on_ours |= over;
            if let Some(ignore) = ignore_update(over, entry.0, entry.1.elapsed().as_millis() as u64) {
                *entry = (over, Instant::now());
                let _ = w.set_ignore_cursor_events(ignore);
            }
        }
        // The keyboard: back to the game once the mouse has left our windows.
        let front = unsafe { GetForegroundWindow() };
        let mut ours = false;
        let mut panel_front = false;
        for label in [WINDOW_LABEL, ITEM_LABEL, PANEL_LABEL, FEATURES_LABEL].into_iter().chain(shown.iter().copied().filter(|l| *l != WINDOW_LABEL)) {
            let Some(x) = app.get_webview_window(label) else { continue };
            if x.hwnd().is_ok_and(|h| h.0 == front.0) {
                if gives_back_on_leave(label) {
                    ours = true;
                } else {
                    panel_front = true;
                }
            }
            // The card and the part windows count only over their places (above):
            // their see-through edges are the game.
            if label != WINDOW_LABEL && parts::part_of(label).is_none() && cursor && x.is_visible().unwrap_or(false) {
                if let (Ok(pos), Ok(size)) = (x.outer_position(), x.outer_size()) {
                    on_ours |= p.x >= pos.x && p.x < pos.x + size.width as i32 && p.y >= pos.y && p.y < pos.y + size.height as i32;
                }
            }
        }
        if give_back(ours, on_ours, typing) && !panel_front {
            focus_game();
        }
        // A real click into the game while a window from the card had the
        // keyboard: that window closes (2.1.34; passing over does not).
        let game_front = !panel_front && !ours && crate::loyd::games::poe2_in_front();
        if closes_on_game_click(was_panel_front, game_front) {
            for label in [PANEL_LABEL, FEATURES_LABEL] {
                if let Some(x) = app.get_webview_window(label) {
                    let _ = x.hide();
                }
            }
        }
        was_panel_front = panel_front;
    }
}

#[cfg(not(windows))]
fn hover(_app: tauri::AppHandle, _state: Arc<Mutex<Poe2>>) {}

/// The follower: find the log, read what is new, keep the run, show the
/// window while the game runs.
fn follow(app: tauri::AppHandle, state: Arc<Mutex<Poe2>>, dir: PathBuf) {
    let mut tail: Option<tail::Tail> = None;
    let mut last_search = Instant::now() - Duration::from_secs(60);
    let mut last_slow = Instant::now() - Duration::from_secs(60);
    let mut patterns_stamp = None;
    let mut key_labels = keys::labels(&dir);
    let mut held: Vec<(keys::Action, String)> = Vec::new();
    // 2.1.37e: the first look at the game (the app starting) is no game start.
    let mut first_look = true;
    let mut reset_seen: Option<Option<String>> = None;
    let mut open_seen: Option<Option<String>> = None;
    let mut card_panel_seen: Option<Option<String>> = None;
    let mut trade_test_seen: Option<Option<String>> = None;
    let mut filter_seen: Option<Option<String>> = None;
    // The filter's step or its sounds changed (window or Settings): written anew.
    let mut filter_look: Option<(Option<String>, Option<String>)> = None;
    // 2.1.28: the loot filter by itself, once a session with PoE2 running.
    let mut filter_auto = false;
    // 2.1.40: the new league told once (the first game start after the launch).
    let mut league_told = false;
    let mut unknown_at = Instant::now();
    let mut game_since: Option<(Instant, std::time::SystemTime)> = None;
    let mut fs_told = false;
    // loyd.gg's data again every 30 minutes while PoE2 runs, or on the button.
    let mut data_at = crate::clock::now_ms();
    let mut data_seen: Option<Option<String>> = None;
    // 2.1.35: "Deine Meldung wurde behoben" – asked at the start, then every 30 minutes.
    let mut reports_at: i64 = 0;
    // 2.1.32: Settings → Über: "📁 Ordner auswählen", "🎒 Meine Ausrüstung" (a new value each press).
    let mut settings_asks: [Option<Option<String>>; 2] = [None, None];
    let data_busy = Arc::new(std::sync::atomic::AtomicBool::new(false));
    // Only while PoE2 is in front (or one of ours): when it last was.
    let mut only_front = true;
    let mut front_at = Instant::now();
    let mut race_at: Option<Instant> = None;
    let mut panes_seen = panes::seq();
    loop {
        // Spieltest j (Loyd: „kommen sofort wieder, wenn es zu ist“): a game window opened or closed wakes the loop at once.
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(25));
            if panes::seq() != panes_seen {
                break;
            }
        }
        panes_seen = panes::seq();
        let slow = last_slow.elapsed() >= Duration::from_secs(2);
        // A folder picked by the player (Ordner auswählen): look again now.
        if std::mem::take(&mut state.lock().x.log_repick) {
            tail = None;
            last_search = Instant::now() - Duration::from_secs(60);
        }
        // Umbau, Teil C: while the Vorführ-Modus runs the log is not read at all (what came meanwhile is read after).
        let log_off = demo::blocks();
        if !log_off && tail.is_none() && last_search.elapsed() >= Duration::from_secs(if game_running() { 10 } else { 30 }) {
            last_search = Instant::now();
            if let Some(path) = tail::find(override_path(&dir).as_deref()) {
                if let Ok(t) = tail::Tail::at_end(path.clone()) {
                    tracing::info!("loyd poe2: following {}", path.display());
                    // 2.1.37c: who plays – from the log, before the state is taken (a big
                    // log is read back only as far as needed, TEST-30: a level-16 character
                    // showed as "Neuer Charakter").
                    let (patterns, known) = {
                        let s = state.lock();
                        (s.patterns.clone(), s.run.character.is_some())
                    };
                    let history = t.history(HISTORY_BYTES);
                    let found = if known { Found::Nothing } else { who_plays(&patterns, &t, &history) };
                    // 2.2.0: the passive points since the last login, also when it lies before what is
                    // replayed (a long session): read back in pieces only to that login (passives.rs).
                    let older: Vec<String> = if history.iter().any(|l| l.contains("***** LOG FILE OPENING *****") || parser::message(l).is_some_and(parser::is_char_select)) {
                        Vec::new()
                    } else {
                        let mut pieces: Vec<Vec<String>> = Vec::new();
                        t.scan_back(HISTORY_BYTES, 4 * 1024 * 1024, 64 * 1024 * 1024, |piece| {
                            pieces.push(piece.to_vec());
                            passives::since_login(&pieces[pieces.len() - 1..]).1
                        });
                        passives::since_login(&pieces).0
                    };
                    if let Found::Char { name, level, .. } = &found {
                        crate::loyd::diag::line(&format!("poe2: playing from the log: level {level} ({} chars of name)", name.chars().count()));
                    }
                    let mut s = state.lock();
                    let now = crate::clock::now_ms();
                    // The log's last line (a map left open when the game closed ends there).
                    s.x.log_last = history.iter().rev().find_map(|l| parser::line_time(l)).unwrap_or(0);
                    for l in &history {
                        if let Some(e) = parser::parse_line(&patterns, l) {
                            s.collect(&e, parser::line_time(l).unwrap_or(now));
                        }
                    }
                    let events: Vec<parser::Event> = history.iter().filter_map(|l| parser::parse_line(&patterns, l)).collect();
                    for l in &history {
                        if let Some(n) = parser::message(l).and_then(parser::joined) {
                            s.x.joined.insert(n.to_string());
                        }
                    }
                    if s.run.character.is_none() {
                        if let Found::Char { name, class, level } = &found {
                            // Before the replay: a new character started after it is seen as one.
                            s.run.character = Some(name.clone());
                            s.run.level = *level;
                            s.run.class = Some(class.clone());
                        }
                    }
                    // 2.3.1 (#45): what the player said, and what was only counted on trust.
                    let before = s.who_before();
                    // 2.1.37c: windows only once the log shows an area (the replay decides).
                    s.x.in_menu = true;
                    // 2.2.0: 2.2.0i's wrong ticks away once; then the points of this session from before the
                    // replayed part (file order) – only the session logic, the run is the replay's.
                    s.undo_old_passives();
                    s.x.pass_owner = None;
                    s.x.pass_waiting.clear();
                    for l in &older {
                        if let Some(e) = parser::parse_line(&patterns, l) {
                            s.passive_session(&e, now, false);
                        }
                    }
                    for e in &events {
                        s.apply_event(e, now, false);
                    }
                    s.save_passives();
                    // Found further back than what was replayed: its level and class from that line.
                    if let Found::Char { name, class, level } = &found {
                        if s.run.character.as_deref() == Some(name.as_str()) {
                            s.run.level = s.run.level.max(*level);
                            if s.run.class.is_none() {
                                s.run.class = Some(class.clone());
                            }
                        }
                    }
                    // 2.1.37d: ticks kept without a name (2.1.36 and before, or a new character that
                    // was none) belong to the character playing now – nothing is lost.
                    s.adopt_unnamed_ticks();
                    let timed: Vec<(i64, parser::Event)> = history.iter().filter_map(|l| Some((parser::line_time(l).unwrap_or(0), parser::parse_line(&patterns, l)?))).collect();
                    s.who_after(before, &timed, now, game_running());
                    // The campaign so far: up to the furthest area this character entered.
                    s.catch_up_furthest();
                    // Maps run while the app was closed (the log's own times;
                    // what the tracker already has is skipped).
                    let newest = s.x.maps.newest();
                    let mut maps_changed = false;
                    for l in &history {
                        if let (Some(e), Some(at)) = (parser::parse_line(&patterns, l), parser::line_time(l)) {
                            if at > newest {
                                maps_changed |= s.map_event(&e, at);
                            }
                        }
                    }
                    if maps_changed {
                        s.save_maps();
                    }
                    s.note_area(false);
                    // Settings → Über shows which file is read.
                    set_setting(LOG_SHOWN_KEY, &path.display().to_string());
                    s.log_path = Some(path);
                    s.changed();
                    tail = Some(t);
                }
            }
        }
        if let Some(t) = tail.as_mut().filter(|_| !log_off) {
            match t.read_new() {
                Ok(lines) if !lines.is_empty() => {
                    let mut s = state.lock();
                    let patterns = s.patterns.clone();
                    let now = crate::clock::now_ms();
                    let mut any = false;
                    for line in &lines {
                        any |= s.take_line(&patterns, line, now);
                    }
                    if any {
                        s.changed();
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!("loyd poe2: {} unreadable ({e}), looking again", t.path.display());
                    tail = None;
                    state.lock().log_path = None;
                }
            }
        }
        if slow {
            last_slow = Instant::now();
            // 2.1.47: the live note and a report's answer, when the moment is safe.
            state.lock().check_attention(crate::clock::now_ms());
            // 2.2.0l: the character's Ascendancy points from the whole log, once per character and Ascendancy.
            scan_asc(&state);
            // 2.1.37: windows off every screen (a monitor gone) come back.
            parts::rescue(&app, &state);
            // A map left for 20 minutes is over (Karten-Tracker).
            {
                let mut s = state.lock();
                let (last, running) = (s.x.log_last, s.game_running);
                if s.x.maps.tick(crate::clock::now_ms(), last, running) {
                    s.save_maps();
                }
            }
            // The patterns file, changed by hand: read again.
            let stamp = std::fs::metadata(dir.join("poe2-patterns.json")).and_then(|m| m.modified()).ok();
            if stamp != patterns_stamp {
                patterns_stamp = stamp;
                state.lock().patterns = load_patterns(&dir);
            }
            // Hotkeys changed in Settings: taken below.
            key_labels = keys::labels(&dir);
            // The area collector: written when it learned something; "Gesammelte
            // Gebiete öffnen" (Settings) writes it and shows it in Explorer.
            let open_areas = setting(&dir, OPEN_AREAS_KEY);
            let pressed = open_seen.as_ref().is_some_and(|o| *o != open_areas);
            open_seen = Some(open_areas);
            let version = app.package_info().version.to_string();
            let written = {
                let mut s = state.lock();
                if s.collector_dirty || pressed { s.write_collected(&version) } else { None }
            };
            if let (true, Some(path)) = (pressed, written) {
                show_in_explorer(&path);
            }
            only_front = setting(&dir, FRONT_KEY).as_deref() != Some("false");
            // Spieltest j: „Bei offenen Spielfenstern ausblenden“ (on by default).
            panes::set_on(setting(&dir, panes::KEY).as_deref() != Some("false"));
            // Spieltest n: the hint „Truhe oder Händler offen?“ – on until done once or „Nicht mehr anzeigen“.
            panes::set_hint_on(setting(&dir, panes::HINT_KEY).as_deref() != Some("false"));
            panes::set_editing(state.lock().x.layout.edit);
            if panes::take_hint_off() {
                set_setting(panes::HINT_KEY, "false");
            }
            // "Karte anpassen" pressed in Settings: its window.
            let cp = setting(&dir, "loyd.poe2.cardPanel");
            if card_panel_seen.as_ref().is_some_and(|o| *o != cp) {
                if let Some(open) = crate::loyd::guide::PANEL.get() {
                    open(Some("/panel?mode=card"));
                }
            }
            card_panel_seen = Some(cp);
            // Settings → "Beispiel zeigen": a made-up request (no buyer needed).
            let tt = setting(&dir, trade::TEST_KEY);
            if trade_test_seen.as_ref().is_some_and(|o| *o != tt) {
                let mut s = state.lock();
                let lang = s.x.game_lang.clone().unwrap_or_else(|| language(&dir));
                s.note_trade(trade::example(&lang, crate::clock::now_ms()));
            }
            trade_test_seen = Some(tt);
            // Settings → "Leveling-Filter installieren": write it, then the steps.
            let fi = setting(&dir, filter::INSTALL_KEY);
            if filter_seen.as_ref().is_some_and(|o| *o != fi) {
                state.lock().write_filter();
                if let Some(open) = crate::loyd::guide::PANEL.get() {
                    open(Some("/panel?mode=filter"));
                }
            }
            filter_seen = Some(fi);
            // The log: not found while PoE2 runs (20 s), or not written since the
            // game started (10 min): the card says so, with "Ordner auswählen".
            let running = game_running();
            if running && game_since.is_none() {
                game_since = Some((Instant::now(), std::time::SystemTime::now()));
            } else if !running {
                game_since = None;
            }
            let help = match (game_since, tail.as_ref()) {
                (Some((at, _)), None) if at.elapsed() >= Duration::from_secs(20) => Some("missing"),
                (Some((at, started)), Some(t)) if at.elapsed() >= Duration::from_secs(600) => {
                    let written = std::fs::metadata(&t.path).and_then(|m| m.modified()).ok();
                    written.is_some_and(|w| w < started).then_some("stale")
                }
                _ => None,
            };
            if state.lock().x.log_help != help {
                if let Some(h) = help {
                    crate::loyd::diag::line(&format!("poe2 log: {h}"));
                }
                state.lock().x.log_help = help;
            }
            // Exclusive full screen: the card cannot be seen over the game. Said
            // once a session, in our window (seen as soon as the player leaves the game).
            let fs = running && crate::loyd::games::poe2_in_front() && exclusive_fullscreen();
            if fs && !fs_told {
                fs_told = true;
                crate::loyd::diag::line("poe2: exclusive full screen");
                // No message box: it would pull the game out of full screen.
                if let Some(open) = crate::loyd::guide::PANEL.get() {
                    open(Some("/panel?mode=fullscreen"));
                }
            }
            state.lock().x.fullscreen = fs;
            // Every 10 minutes: what the patterns did not read (kinds and counts only).
            if unknown_at.elapsed() >= Duration::from_secs(600) {
                unknown_at = Instant::now();
                let counts = std::mem::take(&mut state.lock().x.unknown_lines);
                if !counts.is_empty() {
                    crate::loyd::diag::line(&format!("poe2 log: lines not recognised (kind: count): {counts:?}"));
                }
            }
            let look = (setting(&dir, filter::TIER_KEY), setting(&dir, filter::SOUND_KEY));
            if filter_look.as_ref().is_some_and(|o| *o != look) && filter::installed() {
                let ok = state.lock().write_filter().is_some_and(|r| r["ok"] == true);
                if ok {
                    let text = match language(&dir).as_str() {
                        "en" => "🧹 Loot filter written anew – reload it once in the game (↻ next to the filter).",
                        "fr" => "🧹 Filtre réécrit – recharge-le une fois en jeu (↻ à côté du filtre).",
                        _ => "🧹 Loot-Filter neu geschrieben – im Spiel einmal neu laden (↻ neben dem Filter).",
                    };
                    state.lock().push_note(text.to_string(), "toast", 5_000, crate::clock::now_ms());
                }
            }
            filter_look = Some(look);
            for (i, key) in [PICK_LOG_ASK_KEY, GEAR_OPEN_KEY].into_iter().enumerate() {
                let v = setting(&dir, key);
                if settings_asks[i].as_ref().is_some_and(|o| *o != v) {
                    if i == 0 {
                        let d = dir.clone();
                        std::thread::spawn(move || pick_log(&d));
                    } else if let Some(open) = crate::loyd::guide::PANEL.get() {
                        open(Some("/panel?mode=gear"));
                    }
                }
                settings_asks[i] = Some(v);
            }
            let dc = setting(&dir, data::CHECK_KEY);
            let pressed = data_seen.as_ref().is_some_and(|o| *o != dc);
            data_seen = Some(dc);
            let due = game_running() && crate::clock::now_ms() - data_at >= data::EVERY_MS;
            if (pressed || due) && std::env::var_os("LOYD_NO_DOWNLOAD").is_none() && !data_busy.swap(true, std::sync::atomic::Ordering::AcqRel) {
                data_at = crate::clock::now_ms();
                let (state, dir, busy) = (state.clone(), dir.clone(), data_busy.clone());
                std::thread::Builder::new().name("loyd-poe2-data".into()).spawn(move || {
                    data::refresh(&state, &dir);
                    busy.store(false, std::sync::atomic::Ordering::Release);
                }).ok();
            }
            if reports::due(reports_at, crate::clock::now_ms(), game_running()) && !state.lock().x.reports.is_empty() && std::env::var_os("LOYD_NO_DOWNLOAD").is_none() && !crate::loyd::remote::off(reports::OFF) {
                reports_at = crate::clock::now_ms();
                let (state, dir) = (state.clone(), dir.clone());
                std::thread::Builder::new().name("loyd-poe2-reports".into()).spawn(move || check_reports(&state, &dir)).ok();
            }
            // PoE2 runs: our filter file is put there (or brought up to date)
            // by itself; "Dein Loot-Filter ist bereit!" until "Erledigt ✓".
            if game_running() && !league_told && filter::one_oh_at(crate::clock::now_ms()) {
                league_told = true;
                if setting(&dir, LEAGUE_NOTE_KEY).as_deref() != Some("true") {
                    set_setting(LEAGUE_NOTE_KEY, "true");
                    let text = league_note(&language(&dir)).to_string();
                    state.lock().push_note(text, "info", 15_000, crate::clock::now_ms());
                }
            }
            // 2.1.50 (NACHTEST 7): on a new install with PoE2 already running, this dialog came in the same
            // window right after the first start's three questions and took their place – it waits for them.
            if game_running() && !filter_auto && !crate::loyd::remote::off("filter") && !setup_open() {
                filter_auto = true;
                let fresh = !filter::installed();
                let old = filter::outdated();
                let done = setting(&dir, filter::DONE_KEY).as_deref() == Some("true");
                if fresh || old {
                    let ok = state.lock().write_filter().is_some_and(|r| r["ok"] == true);
                    if ok && old {
                        let mut s = state.lock();
                        let text = match language(&dir).as_str() {
                            "en" => "🧹 Loot filter updated – reload it once in the game (Options → Game → Item filter).",
                            "fr" => "🧹 Filtre mis à jour – recharge-le une fois en jeu (Options → Jeu → Filtre d’objets).",
                            _ => "🧹 Loot-Filter aktualisiert – im Spiel einmal neu laden (Optionen → Spiel → Gegenstandsfilter).",
                        };
                        s.push_note(text.to_string(), "info", 8_000, crate::clock::now_ms());
                    }
                } else if state.lock().x.filter_result.is_none() {
                    state.lock().write_filter();
                }
                if !done && filter::installed() {
                    if let Some(open) = crate::loyd::guide::PANEL.get() {
                        open(Some("/panel?mode=filter"));
                    }
                }
            }
            // Loyd's act times (the race), every 3 minutes while PoE2 runs.
            if game_running() && !crate::loyd::remote::off("rennen") && setting(&dir, hints::RACE_KEY).as_deref() != Some("false") && race_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(180)) {
                race_at = Some(Instant::now());
                let state = state.clone();
                std::thread::Builder::new()
                    .name("loyd-poe2-loyd".into())
                    .spawn(move || {
                        if let Ok(text) = route::fetch_first(&hints::TIMES_URLS, |t| t.contains("loyd-poe2-zeiten")) {
                            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                            let mut s = state.lock();
                            s.x.loyd = hints::loyd_times(&v);
                            s.x.loyd_stand = hints::loyd_stand(&v);
                        }
                    })
                    .ok();
            }
            // "Position zurücksetzen" in Settings: a new value each press.
            let reset = setting(&dir, RESET_KEY);
            if reset_seen.is_none() {
                reset_seen = Some(reset.clone());
            } else if reset_seen.as_ref() != Some(&reset) {
                reset_seen = Some(reset);
                crate::loyd::diag::line("windows: places reset");
                state.lock().scale = 1.0;
                let _ = std::fs::remove_file(dir.join("poe2-window.json"));
                let _ = std::fs::remove_file(dir.join("poe2-scale.json"));
                reset_place(&app);
                crate::loyd::games::reset_places(&app);
                parts::reset(&app, &state);
            }
        }
        // Every half second: the game started or closed holds or frees the keys.
        let running = game_running();
        let want = keys::wanted(running && !crate::loyd::games::hidden(crate::loyd::games::POE2), crate::loyd::games::poe2_in_front(), &key_labels);
        if want != held {
            tracing::info!("loyd poe2: keys now {want:?} (game running: {running})");
            hotkeys(&app, state.clone(), &want);
            held = want;
        }
        let (show, hidden) = {
            let mut s = state.lock();
            let first = std::mem::replace(&mut first_look, false);
            if s.game_running != running {
                s.game_running = running;
                // 2.1.37c: a game (re)started is at its login until the log shows an area.
                // 2.1.37e (TEST-32: the app started while already in Clearfell showed only
                // the knob): the app starting with the game running is no game start – the
                // log read at the start decides.
                if login_after_game_change(first, running) {
                    s.x.in_menu = true;
                }
                if running {
                    s.start_session();
                } else if let Some(r) = s.end_session() {
                    crate::loyd::diag::line(&format!("poe2 session over: {} min", r["minutes"]));
                    // A mini session (under 10 minutes, nothing new): only on the button.
                    if Poe2::recap_worth(&r) {
                        if let Some(open) = crate::loyd::guide::PANEL.get() {
                            open(Some("/panel?mode=recap"));
                        }
                    }
                }
                if !running {
                    // Closed: the time stands until the game moves again.
                    s.run.idle();
                }
            }
            s.session_baseline();
            if slow {
                s.save();
            }
            // Shown with the log, or to say it is missing (2.1.31).
            (s.log_path.is_some() || s.x.log_help.is_some(), s.window_hidden)
        };
        {
            // Shown when PoE2 is the game to show (games.rs), or opened by hand
            // from the start page (then also without a log, to set it up).
            let by_hand = crate::loyd::games::manual(crate::loyd::games::POE2);
            let auto = crate::loyd::games::visible(crate::loyd::games::POE2) && show && !hidden;
            // 2.1.50: the overlay hidden (F7) still lets the one-time notes through.
            let auto_any = crate::loyd::games::visible(crate::loyd::games::POE2) && show;
            // Alt-Tab to Discord or the browser: the card goes, and comes back
            // with PoE2 (not for a moment between windows: no flicker).
            // loyd-overlay: Spieltest p (Loyd: „Overlays liegen über dem Hauptfenster“) – the main window in front is
            // like Chrome or Discord: the overlays go (the overlays, the panel and its ⚙ windows still count as the game's).
            let hub = tauri::Manager::get_webview_window(&app, crate::loyd::games::START_LABEL).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
            // 2.4.0 (in the game 02.01.2027: the boxes lay over „Was kann die App?“ and hid its buttons): that large window counts
            // like the main window while it is open – the overlays go, and come back when it closes or the game is clicked.
            let big = tauri::Manager::get_webview_window(&app, FEATURES_LABEL).filter(|w| w.is_visible().unwrap_or(false)).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
            let hub = big.or(hub);
            let (ok, hub_front, covered) = front_ok(hub);
            if !only_front || !running || ok {
                front_at = Instant::now();
            }
            // 2.3.1 (Loyd: „die Overlays liegen weiter über dem Hauptfenster“): the main window lying over the game counts by
            // where it is, not by which window Windows calls the front one – shown again, an overlay of ours could be that
            // one, and they stayed. At once, and also with „Nur zeigen, wenn PoE2 vorne ist“ off.
            let hub_front = hub_front || covered;
            // What showed when the main window came to the front: its preview stays „Live“ for those.
            {
                let mut live = LIVE_PARTS.lock();
                if !(hub_front && running && (covered || !ok)) {
                    *live = None;
                } else if live.is_none() {
                    *live = Some(parts::shown_labels().iter().filter_map(|l| parts::part_of(l)).map(str::to_string).collect());
                }
            }
            let front = front_at.elapsed() < Duration::from_millis(1200) && !(covered && running);
            // 2.1.37: the card for "Alles in einer Karte", else the part windows
            // (and the knob always); folded in by the knob: only the knob.
            // Umbau (Loyd: „bei mir lagen sie auf dem Desktop“): only while PoE2 runs – never on the desktop.
            // Umbau, Teil C: the Vorführ-Modus shows every overlay that is on – without the game.
            let all = demo::on() || (by_hand || auto) && front && running;
            // 2.1.37b/c: at the login and the character selection – until the log shows an
            // area – only the knob; opened by hand (the preview after the first start) all.
            // (By hand without the game – the preview – all show; with the game the log decides.)
            let (windows, collapsed, in_menu) = { let s = state.lock(); (s.x.layout.windows(), s.x.layout.collapsed, s.x.in_menu && s.game_running && !demo::on()) };
            // loyd-overlay: Spieltest o – in the game world only with the game running and an area since the last login.
            panes::set_world({ let s = state.lock(); !s.x.in_menu && s.game_running });
            show_window(&app, all && !windows && !collapsed && !in_menu);
            parts::sync(&app, &state, all, in_menu);
            // 2.1.39: the big tour (its own window over the others) while the overlay shows.
            tour::sync(&app, &state, all && !collapsed && !in_menu && !demo::on());
            // The notes' window: while PoE2 is the game shown and they are on.
            // 2.1.47: a live or answer note shows also with callouts and the build off; it takes clicks.
            let kind = state.lock().note_kind_now(crate::clock::now_ms());
            let mine = matches!(kind, Some("live" | "reply" | "update" | "pane" | "itemoff" | "dropped" | "who" | "paused" | "setup"));
            // 2.1.50: live, answer and update show also with the overlay hidden (F7, the knob) – tips do not.
            // Umbau, Teil C: no notes over the recording while the Vorführ-Modus runs.
            let notes = !demo::on() && front && ((by_hand || auto) && { let s = state.lock(); s.callouts_on() || s.build_on() } || (by_hand || auto_any) && mine);
            {
                let mut s = state.lock();
                s.x.unseen = !((by_hand || auto_any) && front);
                // 2.3.1: overlays left out – said from the moment it can be seen in the game (not at the login, not in the panel).
                if s.x.drop_wait && !s.x.unseen && s.game_running && !s.x.in_menu && !s.x.layout.edit && !demo::on() {
                    s.x.drop_wait = false;
                    s.x.drop_until = crate::clock::now_ms() + DROP_SHOWN_MS;
                }
                s.picks_hint_now(crate::clock::now_ms());
            }
            let form = state.lock().x.who.form;
            show_callout_window(&app, notes, notes && mine, kind == Some("toast"), note_size(kind, form));
            // Kaufanfragen: also with PoE2 not in front (a buyer waits).
            let trades = !state.lock().x.trades.is_empty();
            wins::show_trade_window(&app, trades);
        }
    }
}

/// loyd-overlay: Spieltest p – the overlays that showed when the main window came to the front (None while it is not):
/// hidden only because the main window is in front, its preview shows them „Live“, not as an example.
static LIVE_PARTS: Mutex<Option<Vec<String>>> = parking_lot::const_mutex(None);

/// Whether the overlays may show: PoE2 in front, one of our windows (the overlays, the panel, its ⚙ windows) – but not
/// the main window (Spieltest p: it is like any other program) –, or no window at all (between two).
/// 2.3.1: the main window in front *beside* the game (a second screen) leaves them: nothing of the game is covered.
pub fn front_is_ok(poe2: bool, none: bool, ours: bool, main_window: bool, beside: bool) -> bool {
    poe2 || none || ours && (!main_window || beside)
}

/// How the main window lies to the game (2.3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainWindow {
    /// Closed, minimized, behind the game or behind another program – or no game's window to lie over.
    Away,
    /// Seen, but not over the game (a second screen).
    Beside,
    /// Seen over the game: every overlay goes.
    Over,
}

/// A window's place (px: left, top, right, bottom).
pub type Area = (i32, i32, i32, i32);

/// 2.3.1: `hub` and `game`: their places when shown and not minimized; `above`: the main window stands over the game in
/// the order of windows; `hidden_by`: the place of another program's window in front (not ours, not the game).
/// A maximized window reaches a few pixels onto the next screen: only more than 40 px each way is „over“.
pub fn main_window_lies(hub: Option<Area>, game: Option<Area>, above: bool, hidden_by: Option<Area>) -> MainWindow {
    let (Some(h), Some(g)) = (hub, game) else { return MainWindow::Away };
    if hidden_by.is_some_and(|o| o.0 <= h.0 + 8 && o.1 <= h.1 + 8 && o.2 >= h.2 - 8 && o.3 >= h.3 - 8) {
        return MainWindow::Away;
    }
    let over = h.2.min(g.2) - h.0.max(g.0) > 40 && h.3.min(g.3) - h.1.max(g.1) > 40;
    match (over, above) {
        (true, true) => MainWindow::Over,
        (true, false) => MainWindow::Away,
        (false, _) => MainWindow::Beside,
    }
}

/// `front_is_ok` now, whether the main window (`hub`, its handle) is the one in front, and whether it lies over the game.
#[cfg(windows)]
fn front_ok(hub: Option<isize>) -> (bool, bool, bool) {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, GW_HWNDNEXT};
    let poe2 = crate::loyd::games::poe2_in_front();
    let front = unsafe { GetForegroundWindow() };
    let mut pid = 0u32;
    if !front.0.is_null() {
        unsafe { GetWindowThreadProcessId(front, Some(&mut pid)) };
    }
    let ours = pid == std::process::id();
    let area = |h: HWND| -> Option<Area> {
        let mut r = RECT::default();
        let seen = !h.0.is_null() && unsafe { IsWindowVisible(h) }.as_bool() && !unsafe { IsIconic(h) }.as_bool();
        (seen && unsafe { GetWindowRect(h, &mut r) }.is_ok()).then_some((r.left, r.top, r.right, r.bottom))
    };
    let main = hub.map(|h| HWND(h as *mut _));
    let game = crate::loyd::games::poe2_window();
    let hub_area = main.and_then(area);
    let lies = if hub_area.is_some() {
        // From the main window down: is the game below it?
        let mut below = main.and_then(|h| unsafe { GetWindow(h, GW_HWNDNEXT) }.ok());
        let mut above = false;
        for _ in 0..4096 {
            let Some(h) = below.filter(|h| !h.0.is_null()) else { break };
            if Some(h) == game {
                above = true;
                break;
            }
            below = unsafe { GetWindow(h, GW_HWNDNEXT) }.ok();
        }
        main_window_lies(hub_area, game.and_then(area), above, if poe2 || ours || front.0.is_null() { None } else { area(front) })
    } else {
        MainWindow::Away
    };
    let main_window = !front.0.is_null() && hub == Some(front.0 as isize);
    // Also with the game reported as the front one: a main window seen over it hides them all the same.
    (front_is_ok(poe2, front.0.is_null(), ours, main_window, lies == MainWindow::Beside), main_window, lies == MainWindow::Over)
}

#[cfg(not(windows))]
fn front_ok(_hub: Option<isize>) -> (bool, bool, bool) {
    (true, false, false)
}

/// Move `w` with the pointer while the left button is held; keep the place
/// in `keep` (the app's folder) after.
#[cfg(windows)]
pub fn drag_follow(w: &tauri::WebviewWindow, keep: Option<&str>) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let held = || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000 != 0;
    let cursor = || {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) }.ok().map(|_| (p.x, p.y))
    };
    let (Some(start), Ok(from)) = (cursor(), w.outer_position()) else { return };
    let mut last = (from.x, from.y);
    while held() {
        if let Some(c) = cursor() {
            let to = (from.x + c.0 - start.0, from.y + c.1 - start.1);
            if to != last {
                let _ = w.set_position(tauri::PhysicalPosition::new(to.0, to.1));
                last = to;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if let (Some(dir), Some(file)) = (DIR.get(), keep) {
        let _ = crate::atomic_file::write(&dir.join(file), format!("[{},{}]", last.0, last.1).as_bytes());
    }
}

#[cfg(not(windows))]
pub fn drag_follow(_w: &tauri::WebviewWindow, _keep: Option<&str>) {}

/// The app's folder, for what the window keeps (place).
static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// The module's state, for the icon next to the clock ("Öffnen").
static STATE: std::sync::OnceLock<Arc<Mutex<Poe2>>> = std::sync::OnceLock::new();

/// Umbau (Loyd, 19.12.: „Hauptfenster, wenn PoE2 schon läuft: nicht öffnen – eine kleine Meldung am Rand“):
/// the app started with PoE2 running – a short note that goes by itself.
pub fn hello_note() {
    let Some(state) = STATE.get() else { return };
    let mut s = state.lock();
    let lang = language(&s.dir);
    s.push_note(hello_text(&lang).to_string(), "info", 6_000, crate::clock::now_ms());
}

pub fn hello_text(lang: &str) -> &'static str {
    match lang {
        "en" => "loyd.gg is running – Alt+E for your overlays",
        "fr" => "loyd.gg est lancé – Alt+E pour tes overlays",
        _ => "loyd.gg läuft – Alt+E für deine Overlays",
    }
}

/// Opens a web page in the player's browser (set at the start: shell code
/// stays out of the tests, which reach the server).
static OPEN_URL: std::sync::OnceLock<Box<dyn Fn(&str) + Send + Sync>> = std::sync::OnceLock::new();

pub fn open_in_browser(url: &str) {
    // 2.1.47: a loyd.gg page says it came from the app (?von=app).
    let url = lexikon::from_app(url);
    if let Some(f) = OPEN_URL.get() {
        f(&url);
    }
}

/// 2.2.0l (Loyd: „Loyaler Höllenhund“ allocated on 12.12., the card did not know it): the whole Client.txt read back
/// in another thread – only lines with the playing character's Ascendancy key, counted net – then taken in. The
/// overlay never waits for it; the lock is held only to start and to take the result.
pub fn scan_asc(state: &Arc<Mutex<Poe2>>) {
    // Umbau, Teil C: no reading of the log while the Vorführ-Modus runs.
    if demo::blocks() {
        return;
    }
    let (who, key, path, patterns, others) = {
        let mut s = state.lock();
        let (Some(who), Some(key), Some(path)) = (s.run.character.clone(), s.my_asc_key(), s.log_path.clone()) else { return };
        // The app's other characters (picked a build or seen playing) – a session of theirs is theirs.
        let others: std::collections::BTreeSet<String> = s.picks.keys().chain(s.passives.keys()).filter(|n| **n != who).cloned().collect();
        let patterns = s.patterns.clone();
        if s.x.asc_during.is_some() || s.x.asc_scanned.as_ref().is_some_and(|(w, k)| *w == who && k == key) {
            return;
        }
        s.x.asc_scanned = Some((who.clone(), key.to_string()));
        s.x.asc_during = Some(Vec::new());
        (who, key, path, patterns, others)
    };
    let (state, outer) = (state.clone(), state.clone());
    let spawned = std::thread::Builder::new().name("loyd-poe2-asc".into()).spawn(move || {
        let mut pieces: Vec<Vec<passives::AscMark>> = Vec::new();
        if let Ok(t) = tail::Tail::at_end(path) {
            t.scan_back(0, 8 * 1024 * 1024, u64::MAX, |piece| {
                pieces.push(piece.iter().filter_map(|l| passives::asc_mark(&patterns, l, key)).collect());
                false
            });
        }
        let scan = passives::asc_net(&pieces, &who, &others, crate::loyd::live::LAUNCH_AT.unwrap_or(0));
        let mut s = state.lock();
        if s.asc_scanned(&who, key, &scan) {
            s.changed();
        }
    });
    if spawned.is_err() {
        outer.lock().x.asc_during = None;
    }
}

/// The Discord status line (discord.rs): "Path of Exile 2 · Akt 2 ·
/// Infernalistin · Stufe 23" (the build's Ascendancy, else the class).
pub fn presence(lang: &str) -> Option<String> {
    let s = STATE.get()?.lock();
    let mut parts = vec!["Path of Exile 2".to_string()];
    // 2.1.33: the game, the act (or "Endgame" after a first map), the level –
    // no character name, no class.
    let act = if s.run.act > 10 { s.run.act - 10 } else { s.run.act };
    let who = s.run.character.clone().unwrap_or_default();
    if s.x.maps.any(&who) {
        parts.push("Endgame".into());
    } else if act > 0 {
        parts.push(format!("{} {act}", match lang { "en" => "Act", "fr" => "Acte", _ => "Akt" }));
    }
    // 2.1.37e: the area where you are ("Path of Exile 2 · Akt 1 · Lichtfall"), else the level.
    let area = s.area_json();
    match area["name"].as_str().filter(|n| !n.is_empty() && area["hideout"] != true) {
        Some(n) => parts.push(n.to_string()),
        None if s.run.level > 0 => parts.push(format!("{} {}", match lang { "en" => "Level", "fr" => "Niveau", _ => "Stufe" }, s.run.level)),
        None => {}
    }
    Some(parts.join(" · "))
}

/// The tallest a window may be on its screen (logical px, Windows scaling
/// 100/125/150 % included): 92 % of the screen, so nothing is cut off.
/// 2.1.51b: a window's top so that all of it (`h` high) is between `top` and `bottom` – moved up when it
/// would reach below, never above the top.
pub fn onto_screen(y: i32, h: i32, top: i32, bottom: i32) -> i32 {
    if y + h > bottom { (bottom - h).max(top) } else { y.max(top) }
}

pub fn max_height(w: &tauri::WebviewWindow) -> f64 {
    // 2.1.50 (NACHTEST 50b-6): of the work area (without the taskbar), not the whole screen.
    w.current_monitor().ok().flatten().or_else(|| w.primary_monitor().ok().flatten())
        .map(|m| m.work_area().size.height as f64 / m.scale_factor().max(0.5) * 0.92)
        .unwrap_or(900.0)
        .max(240.0)
}

/// loyd.gg's bug form (LOYDGG-WUENSCHE.md); until it exists, the route page,
/// whose sections each have "Fehler melden".
pub const REPORT_URL: &str = "https://loyd.gg/fehler-melden";

/// 2.1.35: how loyd.gg stands on the reports sent from here. "erledigt": shown
/// once on the card (the number goes with × or "Neue Meldung"); "ignoriert":
/// gone quietly; no answer: again next time.
fn check_reports(state: &Arc<Mutex<Poe2>>, dir: &Path) {
    let Some(url) = reports::query_url(&state.lock().x.reports) else { return };
    // 2.1.50 (NACHTEST 9): a failed ask is written down too (no number, no name) – Meldung 21 left no trace.
    let text = match route::fetch_first(&[url.as_str()], |t| reports::parse(t).is_some()) {
        Ok(t) => t,
        Err(e) => {
            let why = if e.contains("not the expected format") { "not the expected answer" } else if e.contains("HTTP") { "HTTP error" } else { "not reached" };
            crate::loyd::diag::line(&format!("reports: loyd.gg {why} – again later"));
            return;
        }
    };
    let Some(list) = reports::parse(&text) else { return };
    let mut s = state.lock();
    let answered = list.iter().filter(|(_, st)| matches!(st, reports::Status::Done(_) | reports::Status::Answered(_))).count();
    crate::loyd::diag::line(&format!("reports: asked loyd.gg for {} report(s), {} known, {answered} with an answer", s.x.reports.len(), list.len()));
    let mut kept = std::mem::take(&mut s.x.reports);
    let shown = reports::pick(&list, &mut kept, &s.x.report_seen);
    s.x.reports = kept;
    if let Some((nr, answer, fixed)) = shown {
        s.x.report_done = Some((nr, answer));
        s.x.report_fixed = fixed;
    }
    reports::save(dir, &s.x.reports);
    s.changed();
}

/// Opens the bug form, or (no form yet: 404) the route page in the language.
pub fn open_report(url: &str) {
    let lang = url.rsplit("sprache=").next().unwrap_or("de").to_string();
    let there = route::fetch_first(&[REPORT_URL], |_| true).is_ok();
    if there {
        open_in_browser(url);
    } else {
        let prefix = match lang.as_str() { "en" => "/en", "fr" => "/fr", _ => "" };
        open_in_browser(&format!("https://loyd.gg{prefix}/poe2/route"));
    }
}

/// The app (set at the start).
/// 2.4.0: the app closes – what the loop had not saved yet.
pub fn save_at_exit() {
    if let Some(mut s) = STATE.get().and_then(|s| s.try_lock_for(std::time::Duration::from_millis(500))) {
        s.save();
    }
}

pub fn app_handle() -> Option<tauri::AppHandle> {
    APP.get().cloned()
}

/// The app's folder (set at the start).
pub fn app_dir() -> Option<&'static PathBuf> {
    DIR.get()
}

/// "Öffnen" while PoE2 is the game shown: the card back (F7 may have hidden it).
pub fn show_card() {
    if let Some(s) = STATE.get() {
        s.lock().window_hidden = false;
    }
}

/// Where the card starts when nothing is kept, or "Position zurücksetzen".
pub const HOME: (i32, i32) = (40, 160);

/// A kept place only when it lies on a screen now (a monitor removed, a
/// changed resolution: the card would be out of reach).
pub fn place_on_screen(place: Option<(i32, i32)>, screens: &[(i32, i32, i32, i32)]) -> (i32, i32) {
    match place {
        Some((x, y)) if screens.iter().any(|&(sx, sy, w, h)| x + 40 >= sx && x + 40 < sx + w && y + 10 >= sy && y + 10 < sy + h) => (x, y),
        _ => HOME,
    }
}

/// After an overlay click (`path`), where the keyboard goes: to the
/// overlay while the search box is open, else back to the game. Not for the
/// page's own reports (`/poe2/ui`) or a drag, which the player did not end yet.
pub fn focus_after(path: &str, search_open: bool) -> Option<WindowOp> {
    match path {
        // A page opened in the browser, or our own window: they keep it.
        "/poe2/ui" | "/poe2/drag" | "/poe2/item/drag" | "/poe2/item/size" | "/poe2/size" | "/poe2/item/trade" | "/poe2/cardpanel" | "/poe2/build/open" | "/poe2/endgame/open" | "/poe2/gear" => None,
        _ if search_open => Some(WindowOp::Focus),
        _ => Some(WindowOp::GameFocus),
    }
}

/// Give the keyboard back to PoE2. Windows allows it: the overlay, clicked
/// last, is the foreground window.
#[cfg(windows)]
fn focus_game() {
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
    if let Some(h) = crate::loyd::games::poe2_window() {
        let _ = unsafe { SetForegroundWindow(h) };
    }
}

#[cfg(not(windows))]
fn focus_game() {}

#[cfg(windows)]
pub fn game_running() -> bool {
    crate::loyd::games::poe2_window().is_some()
}

#[cfg(not(windows))]
pub fn game_running() -> bool {
    false
}

/// 2.1.50 (NACHTEST 7): the first start's three questions are still to be answered – a dialog
/// that opens by itself (the loot filter's) waits, as they share the one panel window.
/// 50b-4: and the tour after them ("Dein Ziel – …") – one thing at a time: questions, tour, then the filter.
fn setup_open() -> bool {
    crate::loyd::guide::with(|g| first_start_busy(g.setup_due(), g.tour_due().is_some())).unwrap_or(false)
}

/// 2.1.51b: the look as the player chose it, for a report: „Alles“, „Einfach“ or „Karte“.
pub fn report_mode(lean: bool, mode: &str) -> &'static str {
    match (lean, mode) {
        (true, _) | (false, "simple") => "Einfach",
        (false, "card") => "Karte",
        _ => "Alles",
    }
}

/// 2.1.51b: the area for a report: „Die Ardura-Karawane (G2_town)“ – the name one reads and the id.
pub fn report_area(name: &str, id: &str) -> String {
    match (name.trim(), id.trim()) {
        ("", id) => id.to_string(),
        (n, "") => n.to_string(),
        (n, id) if n == id => id.to_string(),
        (n, id) => format!("{n} ({id})"),
    }
}

/// 2.1.50 (50b-4): the first start still shows its questions or its tour.
pub fn first_start_busy(setup_due: bool, tour_due: bool) -> bool {
    setup_due || tour_due
}

/// The overlay window: the page, see-through, on top, clicks pass through to
/// the game. Hidden until the game runs. No rights in the app (its label is
/// in no capability), it only shows the page.
fn create_window(app: &tauri::AppHandle, port: u16, dir: &Path, scale: f64) {
    let place: Option<(i32, i32)> = read_json::<Option<(i32, i32)>>(&dir.join("poe2-window.json"));
    let Ok(url) = format!("http://127.0.0.1:{port}/poe2?view=overlay").parse() else { return };
    crate::loyd::diag::line("poe2 window: building");
    // With the flags every window has (WebView2 refuses a window whose flags
    // differ: TEST-3, no window at all).
    // created once (at the start, `start`) – 2.1.47: never a second one.
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, WINDOW_LABEL, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
        .title("loyd.gg Overlay — Path of Exile 2")
        .inner_size(WINDOW_SIZE.0 * scale, WINDOW_SIZE.1 * scale)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .visible(false)
        .build();
    match built {
        Ok(w) => {
            crate::loyd::diag::line("poe2 window: built");
            let screens: Vec<(i32, i32, i32, i32)> = w
                .available_monitors()
                .unwrap_or_default()
                .iter()
                .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
                .collect();
            let (x, y) = place_on_screen(place, &screens);
            // 2.1.47: wholly on the screen, never half off an edge.
            let size = w.outer_size().map(|s| (s.width as i32, s.height as i32)).unwrap_or((326, 400));
            let (x, y) = parts::pull_in((x, y), size, &screens);
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
            let _ = w.set_ignore_cursor_events(true);
        }
        Err(e) => crate::loyd::diag::line(&format!("poe2 window: not created: {e}")),
    }
}

/// Settings → "Jetzt ausweichen"-Hinweise (on unless "false").
pub const CALLOUTS_KEY: &str = "loyd.poe2.callouts";
const CALLOUT_LABEL: &str = "loyd-poe2-callout";

/// The window for the notes: wide, at the top middle of the screen the
/// game is on, see-through, clicks pass through; empty while no note shows.
fn create_callout_window(app: &tauri::AppHandle, port: u16) {
    let Ok(url) = format!("http://127.0.0.1:{port}/poe2/callout").parse() else { return };
    // created once (at the start, `start`) – 2.1.47: never a second one.
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, CALLOUT_LABEL, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
    .title("loyd.gg Overlay — Hinweis")
    .inner_size(900.0, 150.0)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focused(false)
    .visible(false)
    .build();
    match built {
        Ok(w) => {
            let _ = w.set_ignore_cursor_events(true);
            if let Ok(Some(m)) = w.primary_monitor() {
                let (x, y) = callout_place((m.position().x as f64, m.position().y as f64, m.size().width as f64, m.size().height as f64), m.scale_factor(), false);
                let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
            }
        }
        Err(e) => crate::loyd::diag::line(&format!("callout window: not created: {e}")),
    }
}

/// Spieltest n: the hint's window (logical px) on a screen `sh` logical px high – inside the game's places at the top
/// middle where no overlay ever stands (places.rs `KEEP_OUT` „Gebietsname“ and „Spielfigur“: 0.6 screen heights wide).
/// loyd-overlay: Spieltest o/p (Loyd: „verdeckt Namen im Spiel dahinter“) – narrow and flat (one line, the
/// button small), at the very top: the names of the things around the figure stand lower.
pub fn hint_size(want: (f64, f64), sh: f64) -> (f64, f64) {
    (want.0.min(if want.0 > 440.0 { 0.58 } else { 0.5 } * sh), want.1)
}

/// Where the hint's window stands (physical px): its top at 0.015 screen heights, in the middle.
pub fn hint_place(want: (f64, f64), monitor: (f64, f64, f64, f64), scale: f64) -> (i32, i32) {
    let (mx, my, mw, mh) = monitor;
    let w = hint_size(want, mh / scale.max(0.5)).0 * scale;
    ((mx + (mw - w) / 2.0) as i32, (my + mh * 0.015) as i32)
}

/// Umbau 3: where the notes' window stands – at the top middle, or (a small note, `edge`) at the right edge of the screen.
pub fn callout_place(monitor: (f64, f64, f64, f64), scale: f64, edge: bool) -> (i32, i32) {
    let (mx, my, mw, mh) = monitor;
    if edge {
        ((mx + mw - (900.0 + 18.0) * scale) as i32, (my + mh * 0.30) as i32)
    } else {
        ((mx + (mw - 900.0 * scale) / 2.0) as i32, (my + mh * 0.16) as i32)
    }
}

/// 2.3.1: how large the window of a note with buttons is (logical px, before the screen's own limit); None: the large one.
pub fn note_size(kind: Option<&str>, form: bool) -> Option<(f64, f64)> {
    match kind? {
        "who" if form => Some((470.0, 176.0)),
        "who" => Some((540.0, 104.0)),
        "pane" | "itemoff" | "dropped" | "paused" | "setup" => Some((440.0, 72.0)),
        _ => None,
    }
}

fn show_callout_window(app: &tauri::AppHandle, show: bool, clickable: bool, edge: bool, small: Option<(f64, f64)>) {
    use tauri::Manager;
    // 2.1.47: clicks pass through – except while a live or answer note shows (6–10 s, its own small window).
    static CLICKS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static EDGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    // Spieltest n: the hint „Truhe oder Händler offen?“ takes clicks (its button) – only as large as it is, so the
    // game keeps the clicks around it.
    static SMALL: Mutex<Option<(f64, f64)>> = parking_lot::const_mutex(None);
    let Some(w) = app.get_webview_window(CALLOUT_LABEL) else { return };
    let small_changed = show && std::mem::replace(&mut *SMALL.lock(), small) != small;
    if show && (EDGE.swap(edge, std::sync::atomic::Ordering::SeqCst) != edge || small_changed) {
        if let Ok(Some(m)) = w.primary_monitor() {
            let screen = (m.position().x as f64, m.position().y as f64, m.size().width as f64, m.size().height as f64);
            let (cw, ch) = small.map_or((900.0, 150.0), |s| hint_size(s, screen.3 / m.scale_factor().max(0.5)));
            let _ = w.set_size(tauri::LogicalSize::new(cw, ch));
            let (x, y) = small.map_or_else(|| callout_place(screen, m.scale_factor(), edge), |s| hint_place(s, screen, m.scale_factor()));
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
    }
    let visible = w.is_visible().unwrap_or(false);
    if show && !visible {
        let _ = w.show();
        let _ = w.set_ignore_cursor_events(!clickable);
        CLICKS.store(clickable, std::sync::atomic::Ordering::SeqCst);
    } else if !show && visible {
        let _ = w.hide();
    }
    if show && CLICKS.swap(clickable, std::sync::atomic::Ordering::SeqCst) != clickable {
        let _ = w.set_ignore_cursor_events(!clickable);
    }
}

/// Spieltest n: the hint's words (Ich-Form) and its button.
/// loyd-overlay: Spieltest p – one line at 440 px in every language. Spieltest r (Loyd: „Wegpunkt per Klick – die Overlays
/// bleiben“): the waypoint too, and only Ctrl (the inventory key would open the inventory there).
pub fn pane_hint(lang: &str) -> (String, &'static str) {
    let (text, never) = match lang {
        "en" => ("Chest, vendor or waypoint open? Ctrl – I'll tidy up.", "× Don't show again"),
        "fr" => ("Coffre, marchand ou point de passage ? Ctrl – je range.", "× Ne plus afficher"),
        _ => ("Truhe, Händler, Wegpunkt offen? Strg – ich räume auf.", "× Nicht mehr anzeigen"),
    };
    (text.to_string(), never)
}

/// 2.3.1 (a player missed his gems window): how long „Kein Platz für …“ stays over the game.
pub const DROP_SHOWN_MS: i64 = 15_000;

/// Its words (two names at most, then how many more; one or two lines at 440 px) and buttons.
pub fn dropped_words(names: &[&str], lang: &str) -> (String, [&'static str; 2]) {
    let shown = names.iter().take(2).copied().collect::<Vec<_>>().join(", ");
    let more = match names.len().saturating_sub(2) {
        0 => String::new(),
        n => format!(" +{n}"),
    };
    match lang {
        "en" => (format!("No room for: {shown}{more}"), ["Show anyway", "OK"]),
        "fr" => (format!("Pas de place : {shown}{more}"), ["Afficher", "OK"]),
        _ => (format!("Kein Platz für: {shown}{more}"), ["Doch zeigen", "OK"]),
    }
}

/// Settings → "Gesammelte Gebiete öffnen": its value changes with each press.
pub const OPEN_AREAS_KEY: &str = "loyd.poe2.openAreas";

/// Explorer with `path` selected.
fn show_in_explorer(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
    }
    #[cfg(not(windows))]
    let _ = path;
}

/// Settings → "Position zurücksetzen": its value changes with each press.
pub const RESET_KEY: &str = "loyd.resetPositions";

fn reset_place(app: &tauri::AppHandle) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(WINDOW_LABEL) else { return };
    let _ = w.set_size(tauri::LogicalSize::new(WINDOW_SIZE.0, WINDOW_SIZE.1));
    let _ = w.set_position(tauri::PhysicalPosition::new(HOME.0, HOME.1));
}

fn show_window(app: &tauri::AppHandle, show: bool) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(WINDOW_LABEL) else { return };
    let visible = w.is_visible().unwrap_or(false);
    if show && !visible {
        crate::loyd::diag::line("poe2 window: shown");
        let _ = w.show();
        let _ = w.set_ignore_cursor_events(true);
    } else if !show && visible {
        let _ = w.hide();
    }
}

/// Register the keys as set in Settings (`keys::labels`), and again whenever
/// they change there (`follow` checks): keyboard keys through Windows, mouse
/// side buttons through a hook that only watches.
#[cfg(windows)]
fn hotkeys(app: &tauri::AppHandle, state: Arc<Mutex<Poe2>>, labels: &[(keys::Action, String)]) {
    use crate::platform::hotkeys::{Binding, HotkeyManager};
    let mut bindings = Vec::new();
    let mut mouse: Vec<(u16, keys::Action)> = Vec::new();
    for (action, label) in labels {
        match keys::parse(label) {
            Some(keys::Key::Keyboard { mods, vk }) => {
                let (state, app, action) = (state.clone(), app.clone(), *action);
                bindings.push(Binding {
                    name: format!("poe2:{}", action.key()),
                    description: None,
                    mods,
                    vk,
                    on_fire: Box::new(move || press(&app, &state, action)),
                });
            }
            Some(keys::Key::Mouse(b)) => mouse.push((b, *action)),
            None => {}
        }
    }
    static MANAGER: std::sync::OnceLock<HotkeyManager> = std::sync::OnceLock::new();
    let manager = MANAGER.get_or_init(HotkeyManager::new);
    manager.stop();
    manager.start(bindings, |name, status, _| {
        if status != "ok" {
            tracing::warn!("loyd poe2: key {name} is taken by another program");
        }
    });
    crate::loyd::mouse::set(
        "poe2",
        mouse
            .into_iter()
            .map(|(b, a)| {
                let (app, state) = (app.clone(), state.clone());
                (b, Box::new(move || press(&app, &state, a)) as Box<dyn Fn() + Send>)
            })
            .collect(),
    );
}

#[cfg(not(windows))]
fn hotkeys(_app: &tauri::AppHandle, _state: Arc<Mutex<Poe2>>, _labels: &[(keys::Action, String)]) {}

/// Pause, split or reset, from a key or an overlay button. False for an
/// action that needs the window (`Window`) or a reset still waiting for its
/// second press.
pub fn act(state: &Mutex<Poe2>, action: keys::Action) -> bool {
    let now = crate::clock::now_ms();
    // Umbau, Teil C: the example's clock is no clock of the player's (Vorführ-Modus).
    if demo::on() && matches!(action, keys::Action::StartPause | keys::Action::Split | keys::Action::Reset) {
        return false;
    }
    let mut s = state.lock();
    match action {
        keys::Action::StartPause => {
            s.run.start_or_pause(now);
            // 2.3.1 (#45): paused or resumed by hand – nothing to ask.
            s.x.who.paused = false;
        }
        keys::Action::Split => s.run.split_now(now),
        keys::Action::Reset => {
            if !s.reset_guard.press(now) {
                tracing::info!("loyd poe2: reset armed, press again to reset");
                return false;
            }
            s.run.reset();
        }
        keys::Action::Window | keys::Action::ItemCheck | keys::Action::Tree | keys::Action::PriceCheck | keys::Action::Library | keys::Action::Part(_) => return false,
        // Umbau 2, Teil C: the stopwatch's own key – start or stop.
        keys::Action::Watch => s.x.watch.toggle(now),
        keys::Action::Glossary => {
            s.glossary_open = !s.glossary_open;
            return true;
        }
    }
    s.changed();
    true
}

/// What a key does.
fn press(app: &tauri::AppHandle, state: &Mutex<Poe2>, action: keys::Action) {
    if action == keys::Action::ItemCheck {
        send_copy();
        return;
    }
    // 2.1.48: the price key – copy the item (as the item check) and ask its price, one press.
    if action == keys::Action::PriceCheck {
        if crate::loyd::games::poe2_in_front() {
            *PRICE_NEXT.lock() = Some(crate::clock::now_ms());
            send_copy();
        }
        return;
    }
    if action == keys::Action::Tree {
        wins::tree_toggle(app, state);
        return;
    }
    // Umbau: an overlay's own key – that overlay on or off.
    if let keys::Action::Part(i) = action {
        if let Some(part) = parts::PARTS.get(i as usize) {
            let mut s = state.lock();
            let on = !s.x.layout.is_on(part);
            s.x.layout.set_on(part, on);
            s.x.layout.collapsed = false;
            let dir = s.dir_path().to_path_buf();
            s.x.layout.save(&dir);
            s.dirty = true;
        }
        return;
    }
    // Umbau: Alt+E – the overlay library; open (back in the game with it open): closed, as „Fertig“ (Spieltest k).
    if action == keys::Action::Library {
        if controls_open() {
            controls_done(app);
        } else if let Some(open) = crate::loyd::guide::PANEL.get() {
            open(Some("/control"));
        }
        return;
    }
    if action == keys::Action::Glossary {
        act(state, action);
        // Open: the overlay takes the typing. Closed: back to the game.
        let s = state.lock();
        if let Some(op) = s.window_op.as_ref() {
            op(if s.glossary_open { WindowOp::Focus } else { WindowOp::GameFocus });
        }
        return;
    }
    if action != keys::Action::Window {
        act(state, action);
        return;
    }
    let show = {
        let mut s = state.lock();
        s.window_hidden = !s.window_hidden;
        s.game_running && s.log_path.is_some() && !s.window_hidden
    };
    show_window(app, show);
}


/// The card's window height for its content, `h` CSS px as the page
/// measured it (scale included); the page keeps it within the screen by
/// scrolling its middle, the clock and buttons stay.
pub fn card_height(h: f64) -> f64 {
    h.clamp(200.0, 1600.0)
}

/// A milestone's words ("act" n, "level" n, "asc", "best").
pub fn milestone(lang: &str, what: &str, n: u32) -> String {
    let (de, en, fr) = match what {
        "act" => (format!("🏆 Akt {n} geschafft!"), format!("🏆 Act {n} done!"), format!("🏆 Acte {n} terminé !")),
        "level" => (format!("⭐ Stufe {n}!"), format!("⭐ Level {n}!"), format!("⭐ Niveau {n} !")),
        "asc" => ("✨ Aszendenz geholt!".to_string(), "✨ Ascendancy unlocked!".to_string(), "✨ Ascendance obtenue !".to_string()),
        _ => ("⏱️ Neue Bestzeit!".to_string(), "⏱️ New best time!".to_string(), "⏱️ Nouveau record !".to_string()),
    };
    match lang {
        "en" => en,
        "fr" => fr,
        _ => de,
    }
}

/// A play session (PoE2 started → closed), for the recap.
#[derive(Debug, Clone, Default)]
pub struct Session {
    pub started: i64,
    pub elapsed_at_start: i64,
    pub level_at_start: u32,
    pub deaths_at_start: u32,
    pub character: Option<String>,
    pub areas: std::collections::BTreeSet<String>,
    pub boss_areas: std::collections::BTreeSet<String>,
    pub acts: Vec<(u32, i64, bool)>,
    /// Ascendancy unlocked in this session; the milestones told.
    pub asc: bool,
    pub milestones: Vec<String>,
    /// Acts done faster than Loyd (the race).
    pub beat_loyd: Vec<u32>,
    /// 2.1.26: the dearest item priced in the session ("💎 Bester Fund").
    pub best_find: Option<serde_json::Value>,
}

const RECAPS: &str = "poe2-recaps.json";

/// The recaps kept (newest last, at most 20).
pub fn recaps(dir: &Path) -> Vec<serde_json::Value> {
    read_json::<Vec<serde_json::Value>>(&dir.join(RECAPS))
}

impl Poe2 {
    pub fn start_session(&mut self) {
        self.session = Some(Session {
            started: crate::clock::now_ms(),
            elapsed_at_start: self.run.elapsed(crate::clock::now_ms()),
            level_at_start: self.run.level,
            deaths_at_start: self.run.deaths,
            character: self.run.character.clone(),
            ..Default::default()
        });
        if let Some(id) = self.run.area_id.clone() {
            self.note_session(&parser::Event::Area { id, level: self.run.area_level });
        }
    }

    /// 2.3.3 (in the game 02.01.2027: „+16 Stufen (0 → 16)“ after four minutes in town): the app often learns who plays
    /// after the session began. The session counts from the level first known, and anew for another character.
    pub fn session_baseline(&mut self) {
        let (level, deaths, who) = (self.run.level, self.run.deaths, self.run.character.clone());
        let Some(s) = self.session.as_mut() else { return };
        let other = who.is_some() && s.character.is_some() && s.character != who;
        // Known only now, and not simply the next level of the one playing.
        let found = who.is_some() && s.character.is_none() && level != s.level_at_start && level != s.level_at_start + 1;
        if level > 0 && (s.level_at_start == 0 || other || found) {
            s.level_at_start = level;
            s.deaths_at_start = deaths;
        }
        if who.is_some() && (level > 0 || !other) {
            s.character = who;
        }
    }

    /// What a session sees in the log: the areas.
    pub fn note_session(&mut self, e: &parser::Event) {
        if let parser::Event::Area { id, .. } = e {
            let boss = self.route.find(Some(id), self.run.area_name.as_deref()).is_some_and(|a| a.boss);
            if let Some(s) = self.session.as_mut() {
                s.areas.insert(id.clone());
                if boss {
                    s.boss_areas.insert(id.clone());
                }
            }
        }
    }

    /// The recap of the session now (None: no session).
    pub fn recap_json(&self, now: i64) -> Option<serde_json::Value> {
        let s = self.session.as_ref()?;
        let lang = language(&self.dir);
        let played = (self.run.elapsed(now) - s.elapsed_at_start).max(0);
        // Bosses: an area with a boss the route names; beaten when you went on
        // to a later area of the route (the log has no kill line).
        let index = |id: &str| self.route.areas.iter().position(|a| a.id == id || a.earlier.iter().any(|e| e == id));
        let furthest = s.areas.iter().filter_map(|a| index(a)).max();
        let bosses: Vec<serde_json::Value> = s
            .boss_areas
            .iter()
            .filter_map(|id| {
                let i = index(id)?;
                // 2.4.0: a session begun while its boss still counted as needed – else the area's name stood there as a boss.
                let a = Some(&self.route.areas[i]).filter(|a| a.boss)?;
                let names: Vec<String> = self.boss_cards(a, &lang).iter().filter(|b| !b["optional"].as_bool().unwrap_or(false)).filter_map(|b| b["name"].as_str().map(str::to_string)).collect();
                let name = names.first().cloned().or_else(|| a.name.get(&lang).map(str::to_string))?;
                Some(json!({ "name": name, "beaten": furthest.is_some_and(|f| f > i), "actBoss": a.act_boss }))
            })
            .collect();
        // What the build companion says came with these levels.
        let (from, to) = (s.level_at_start, self.run.level);
        let build = self.run.character.as_deref().and_then(|w| self.picks.get(w)).and_then(|p| p.slug.as_deref()).and_then(|sl| self.builds.get(sl));
        let gems = build.map_or(0, |b| b.gems.iter().filter(|g| g.from > from && g.from <= to).count());
        let class_en = self.run.class.as_deref().and_then(builds::official_of).map(|(en, _)| en.to_string());
        let count = self.progress.count(self.run.character.as_deref().unwrap_or(""), &self.route);
        Some(json!({
            "at": now, "lang": lang, "character": self.run.character.clone().or(s.character.clone()), "class": self.run.class,
            "img": class_en.as_deref().map(builds::img_key), "base": self.run.class.as_deref().is_some_and(builds::is_base_class),
            "clsImg": self.run.class.as_deref().and_then(builds::class_id),
            "build": build.map(|b| b.title.get(&lang).unwrap_or("").to_string()), "buildImg": build.map(|b| builds::img_key(b.asc.get("en").unwrap_or(""))),
            "minutes": played / 60_000, "levelFrom": from, "levelTo": to,
            "areas": s.areas.len(), "bossAreas": s.boss_areas.len(), "bosses": bosses, "deaths": self.run.deaths.saturating_sub(s.deaths_at_start),
            "acts": s.acts.iter().map(|(a, ms, best)| json!({ "act": a, "ms": ms, "best": best })).collect::<Vec<_>>(),
            "points": to.saturating_sub(from), "gems": gems, "asc": s.asc, "milestones": s.milestones,
            "act": if self.run.act > 10 { self.run.act - 10 } else { self.run.act },
            // Always where you are now (TEST-16: short rounds looked empty).
            "now": { "level": to, "act": if self.run.act > 10 { self.run.act - 10 } else { self.run.act }, "done": count.0, "total": count.1 },
            // Levels an hour, from 20 minutes of play and a level gained.
            "perHour": (played >= 20 * 60_000 && to > from).then(|| ((to - from) as f64 * 3_600_000.0 / played as f64 * 10.0).round() / 10.0),
            "beatLoyd": s.beat_loyd,
            // Endgame (2.1.31): the maps of this session.
            "maps": Some(self.x.maps.summary(self.run.character.as_deref().unwrap_or(""), s.started, now)).filter(|m| m["count"].as_u64().unwrap_or(0) > 0),
            "bestFind": s.best_find.as_ref().map(|b| json!({ "name": b["name"], "amount": b["amount"], "currency": b["currency"] })),
        }))
    }

    /// Worth opening by itself: 10 minutes or more, or something happened.
    pub fn recap_worth(r: &serde_json::Value) -> bool {
        r["minutes"].as_i64().unwrap_or(0) >= 10
            || r["points"].as_u64().unwrap_or(0) > 0
            || !r["acts"].as_array().is_none_or(|a| a.is_empty())
            || r["asc"].as_bool().unwrap_or(false)
            || r["maps"]["count"].as_u64().unwrap_or(0) > 0
    }

    /// The game closed: the recap kept (the last 20), the session over.
    pub fn end_session(&mut self) -> Option<serde_json::Value> {
        let r = self.recap_json(crate::clock::now_ms())?;
        self.session = None;
        if r["minutes"].as_i64().unwrap_or(0) < 1 && r["areas"].as_u64().unwrap_or(0) == 0 {
            return None;
        }
        let mut all = recaps(&self.dir);
        all.push(r.clone());
        let skip = all.len().saturating_sub(20);
        let all: Vec<_> = all.into_iter().skip(skip).collect();
        let _ = crate::atomic_file::write(&self.dir.join(RECAPS), serde_json::to_string(&all).unwrap_or_default().as_bytes());
        Some(r)
    }

    /// For the recap window: the session now, else the last one kept.
    pub fn last_recap(&self) -> serde_json::Value {
        self.recap_json(crate::clock::now_ms()).or_else(|| recaps(&self.dir).pop()).unwrap_or(serde_json::Value::Null)
    }
}

impl Poe2 {
    /// The card's look as set (Karte anpassen).
    pub fn card_json(&self) -> serde_json::Value {
        // Moved over at the start (`migrate_card_look`); an old word still reads right.
        // 2.1.37: the part windows draw as their preset says (Einfach / Profi).
        let mode = self.x.layout.mode().unwrap_or_else(|| card_mode_from(setting(&self.dir, CARD_MODE_KEY).as_deref(), false));
        let off: Vec<&str> = CARD_PARTS.iter().copied().filter(|p| setting(&self.dir, &format!("loyd.poe2.card.{p}")).as_deref() == Some("false")).collect();
        let opacity = setting(&self.dir, CARD_OPACITY_KEY).and_then(|o| o.parse::<u32>().ok()).unwrap_or(88).clamp(40, 100);
        let fold = setting(&self.dir, CARD_FOLD_KEY).filter(|v| fold_ok(v)).and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok()).unwrap_or_else(|| json!({}));
        json!({ "mode": mode, "off": off, "opacity": opacity, "fold": fold })
    }

    /// Loyd's act times for the card (empty: none, or switched off).
    fn loyd_json(&self) -> serde_json::Value {
        if setting(&self.dir, hints::RACE_KEY).as_deref() == Some("false") {
            return json!({});
        }
        json!(self.x.loyd.iter().map(|(a, (ms, total))| (a.to_string(), json!({ "ms": ms, "total": total }))).collect::<serde_json::Map<_, _>>())
    }

    fn on(&self, key: &str) -> bool {
        setting(&self.dir, key).as_deref() != Some("false")
    }

    /// An act done: rewards left behind in it ("Nichts vergessen"), the race
    /// against Loyd, Loyd's own time sent (his app only).
    fn act_hints(&mut self, done: &run::ActDone, lang: &str, now: i64) {
        let act = if done.act > 10 { done.act - 10 } else { done.act };
        // The race: Loyd's total at this act against yours (whole runs only).
        let total = self.run.splits.last().map(|s| s.at).unwrap_or(done.ms);
        let whole = self.run.measured_from <= 1;
        if whole && self.on(hints::RACE_KEY) {
            if let Some((_, loyd_total)) = self.x.loyd.get(&done.act).copied().filter(|(_, t)| *t > 0) {
                let words = hints::race_words(total, loyd_total, lang);
                self.push_note(format!("{} {act}: {words}", if lang == "en" { "Act" } else if lang == "fr" { "Acte" } else { "Akt" }), "milestone", 4_000, now);
                if let Some(s) = self.session.as_mut() {
                    if total < loyd_total {
                        s.beat_loyd.push(act);
                    }
                }
            }
        }
        self.send_race(done, total, now);
    }

    /// "Nichts vergessen": the act's ★ rewards not ticked, once each.
    fn act_missed(&mut self, act_no: u32, lang: &str, now: i64) {
        let act = if act_no > 10 { act_no - 10 } else { act_no };
        let who = self.run.character.clone().unwrap_or_default();
        if self.on(hints::MISS_KEY) && !who.is_empty() {
            let told = self.x.told.entry(who.clone()).or_default().clone();
            let missed = hints::missed_in_act(&self.route, &self.progress, &who, act_no, &told, lang);
            if !missed.is_empty() {
                crate::loyd::diag::line(&format!("poe2 act {} done: {} reward(s) not ticked", act_no, missed.len()));
                let first = hints::missed_note(&missed[0], act, lang);
                let more = missed.len() - 1;
                let text = if more > 0 { format!("{first} (+{more})") } else { first };
                self.push_note(text, "miss", 7_000, now);
                for m in &missed {
                    self.x.told.entry(who.clone()).or_default().insert(m.id.clone());
                    self.x.missed.push(json!({ "id": m.id, "text": hints::missed_note(m, act, lang), "area": m.area, "areaId": m.area_id, "reward": m.text }));
                }
                let _ = crate::atomic_file::write(&self.file(TOLD), serde_json::to_string(&self.x.told).unwrap_or_default().as_bytes());
            }
        }
    }

    /// Loyd's app: his time to loyd.gg (the key only in the header).
    fn send_race(&mut self, done: &run::ActDone, total: i64, now: i64) {
        // Only in streamer mode (Settings), with a key (never shown or logged).
        let streamer = setting(&self.dir, hints::STREAMER_MODE_KEY).as_deref() == Some("true") && !crate::loyd::remote::off("rennen");
        if let Some(key) = setting(&self.dir, hints::STREAMER_KEY).filter(|k| streamer && !k.trim().is_empty()) {
            // The league as set, else the current one (launch day: the new one).
            let league = price::league_now(&self.dir, setting(&self.dir, price::LEAGUE_KEY));
            let body = hints::race_post(done.act, done.ms, total, &league, self.run.class.as_deref().unwrap_or(""), now);
            spawn_send(body, key);
        }
    }

    /// Race milestones (2.1.31): level 90, the first map, the first endgame
    /// boss; each once per character, only from Loyd's app (streamer mode
    /// with a key), live only (not from the log read at the start).
    pub fn race_milestones(&mut self, now: i64) {
        let streamer = setting(&self.dir, hints::STREAMER_MODE_KEY).as_deref() == Some("true") && !crate::loyd::remote::off("rennen");
        let Some(key) = setting(&self.dir, hints::STREAMER_KEY).filter(|k| streamer && !k.trim().is_empty()) else { return };
        let Some(who) = self.run.character.clone() else { return };
        let mine: Vec<&maps::Map> = self.x.maps.maps.iter().filter(|m| m.who == who).collect();
        let reached = [
            ("stufe90", self.run.level >= 90),
            ("ersteKarte", !mine.is_empty()),
            ("ersterBoss", mine.iter().any(|m| !self.bosses.for_area(&m.id, "en").is_empty())),
        ];
        let league = price::league_now(&self.dir, setting(&self.dir, price::LEAGUE_KEY));
        let mut sent = false;
        for (what, yes) in reached {
            let id = format!("race:{what}");
            if !yes || self.x.told.get(&who).is_some_and(|t| t.contains(&id)) {
                continue;
            }
            self.x.told.entry(who.clone()).or_default().insert(id);
            let body = hints::milestone_post(what, self.run.elapsed(now), self.run.level, &league, self.run.class.as_deref().unwrap_or(""), now);
            spawn_send(body, key.clone());
            sent = true;
        }
        if sent {
            let _ = crate::atomic_file::write(&self.file(TOLD), serde_json::to_string(&self.x.told).unwrap_or_default().as_bytes());
        }
    }
}

/// Send one race time or milestone to loyd.gg, three tries (the key only in
/// the header, never logged).
fn spawn_send(body: serde_json::Value, key: String) {
    if cfg!(test) {
        return;
    }
    let ua = price::user_agent(env!("CARGO_PKG_VERSION"));
    let what = if body.get("meilenstein").is_some() { "milestone" } else { "act time" };
    std::thread::Builder::new()
        .name("loyd-poe2-race".into())
        .spawn(move || {
            for attempt in 0..3 {
                match hints::send_time(&body, &key, &ua) {
                    Ok(code) => {
                        crate::loyd::diag::line(&format!("poe2 race: {what} sent (HTTP {code})"));
                        if code < 500 {
                            return;
                        }
                    }
                    Err(e) => crate::loyd::diag::line(&format!("poe2 race: {what} not sent ({e})")),
                }
                std::thread::sleep(Duration::from_secs(20 * (attempt + 1)));
            }
        })
        .ok();
}

impl Poe2 {
    /// The card's "Nichts vergessen" box: one gone (×) or all.
    pub fn missed_do(&mut self, what: &str, id: &str) {
        match what {
            "all" => self.x.missed.clear(),
            _ => {
                // 2.1.51c: ✓ „Hab ich“ – ticked too (it was only taken off the list).
                if !id.is_empty() && self.x.missed.iter().any(|m| m["id"].as_str() == Some(id)) {
                    let who = self.run.character.clone().unwrap_or_default();
                    self.progress.set(&who, id, true);
                    self.save_progress();
                }
                self.x.missed.retain(|m| m["id"].as_str() != Some(id));
            }
        }
    }

    /// The player died: in a boss area, the boss box opens with its tips.
    pub fn note_death(&mut self) {
        let here = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref());
        // An endgame boss area (bosses.json `gebiete`) counts too (2.1.31).
        let endgame_boss = self.run.area_id.clone().filter(|id| here.is_none() && !self.bosses.for_area(id, "en").is_empty());
        let Some(id) = here.filter(|a| a.boss).map(|a| a.id.clone()).or(endgame_boss) else { return };
        match self.x.boss_deaths.as_mut() {
            Some((at, n)) if *at == id => *n += 1,
            _ => self.x.boss_deaths = Some((id, 1)),
        }
    }

    /// Karten-Tracker: an area entered, its name, the player's death (at the
    /// log's time). True: the maps changed (to save).
    pub fn map_event(&mut self, e: &parser::Event, at: i64) -> bool {
        let who = self.run.character.clone().unwrap_or_default();
        match e {
            parser::Event::Area { id, level } => self.x.maps.enter(id, *level, &who, at, self.x.waystone_last.as_ref()),
            parser::Event::AreaName(n) => self.x.maps.name(n),
            parser::Event::Death { name } if *name == who => self.x.maps.death(),
            _ => false,
        }
    }

    pub fn save_maps(&self) {
        if !cfg!(test) {
            self.x.maps.save(&self.dir);
        }
    }

    /// "Kampagne geschafft! Deine nächsten Ziele": once the campaign's last
    /// act is done or a map was run; Null before, when hidden or all done.
    fn endgame_json(&self) -> serde_json::Value {
        let Some(who) = self.run.character.as_deref() else { return serde_json::Value::Null };
        let last_act = self.route.last_act();
        let campaign = last_act > 0 && self.run.splits.iter().any(|s| s.act == last_act);
        let mine: Vec<&maps::Map> = self.x.maps.maps.iter().filter(|m| m.who == who).collect();
        if !campaign && mine.is_empty() {
            return serde_json::Value::Null;
        }
        let seen = endgame::Seen {
            maps: mine.len(),
            maps_done: mine.iter().filter(|m| m.done).count(),
            top_area_level: mine.iter().map(|m| m.level).max().unwrap_or(0),
            char_level: self.run.level,
            boss: mine.iter().any(|m| !self.bosses.for_area(&m.id, "en").is_empty()),
        };
        endgame::json(&self.x.endgame, self.x.endgame_done.get(who), &seen, &language(&self.dir))
    }

    /// "Beispiel zeigen" from Was kann die App? (2.1.31): waystone and
    /// crafting in the item window, maps and the plan on the card for two
    /// minutes, the search texts' window.
    pub fn example(&mut self, what: &str, now: i64) {
        let lang = language(&self.dir);
        match what {
            "waystone" => *EXAMPLE_ITEM.lock() = Some(waystone::example(&lang)),
            "craft" => *EXAMPLE_ITEM.lock() = Some(craft::example(&lang).to_string()),
            "maps" => self.x.example_until = now + 120_000,
            "searches" => {
                if let Some(open) = crate::loyd::guide::PANEL.get() {
                    open(Some("/panel?mode=searches"));
                }
            }
            _ => {}
        }
    }

    fn maps_example(&self, now: i64) -> serde_json::Value {
        let lang = language(&self.dir);
        let name = |de: &str, en: &str, fr: &str| match lang.as_str() {
            "en" => en.to_string(),
            "fr" => fr.to_string(),
            _ => de.to_string(),
        };
        let running = 3 * 60_000 + (now - (self.x.example_until - 120_000)).max(0);
        json!({
            "example": true,
            "now": { "name": name("Beispielkarte", "Example map", "Carte d’exemple"), "level": 72, "ms": running, "deaths": 0, "inside": true, "verdict": "careful" },
            "today": { "count": 12, "avgMs": 270_000, "deaths": 2 },
            "history": [
                { "name": name("Sumpf", "Swamp", "Marais"), "level": 71, "ms": 252_000, "deaths": 0, "verdict": "safe" },
                { "name": name("Klippe", "Bluff", "Falaise"), "level": 71, "ms": 318_000, "deaths": 2, "verdict": "danger" },
                { "name": name("Wald", "Forest", "Forêt"), "level": 70, "ms": 240_000, "deaths": 0, "verdict": null },
            ],
        })
    }

    fn endgame_example(&self) -> serde_json::Value {
        let seen = endgame::Seen { maps: 12, maps_done: 11, top_area_level: 72, char_level: 80, boss: false };
        endgame::json(&self.x.endgame, None, &seen, &language(&self.dir))
    }

    /// The plan: a step ticked or unticked by hand, or the plan hidden (×).
    pub fn endgame_do(&mut self, what: &str, id: &str) {
        let who = self.run.character.clone().unwrap_or_default();
        if who.is_empty() {
            return;
        }
        let known = self.x.endgame.steps.iter().any(|s| s.id == id);
        let mine = self.x.endgame_done.entry(who).or_default();
        match what {
            "tick" if known => {
                if !mine.done.remove(id) {
                    mine.done.insert(id.to_string());
                }
            }
            "hide" => mine.hidden = true,
            _ => return,
        }
        if !cfg!(test) {
            endgame::save_done(&self.dir, &self.x.endgame_done);
        }
        crate::loyd::guide::with(|g| g.used("endgamePlan"));
    }

    /// 2.1.43 (launch day): the beginner notes due now (starthilfe.rs): trial, boots, league, gold –
    /// each switchable, each once per character; loyd.gg can switch them off ("starthilfe").
    pub fn beginner_notes(&mut self, now: i64) {
        if crate::loyd::remote::off("starthilfe") {
            return;
        }
        let Some(who) = self.run.character.clone() else { return };
        let dir = self.dir.clone();
        let lang = language(&dir);
        let on = |k: &str| setting(&dir, k).as_deref() != Some("false");
        let told = self.x.starthilfe.get_or_insert_with(|| starthilfe::load(&dir)).clone();
        let notes = starthilfe::due(&who, self.run.act, self.run.level, self.run.area_level, &self.builds.trials, &told, &on, &lang);
        if notes.is_empty() {
            return;
        }
        let set = self.x.starthilfe.get_or_insert_with(Default::default);
        for (id, _) in &notes {
            set.insert(id.clone());
        }
        starthilfe::save(&dir, set);
        for (id, text) in notes {
            self.x.told_now.push((text.clone(), id));
            self.push_note(text, "info", 9_000, now);
        }
    }

    /// A new area: the death count of the last one gone; the level warning.
    pub fn note_new_area(&mut self, now: i64) {
        // 2.1.47: an area change is a safe moment for a note (attention.rs).
        self.x.attn.area(now);
        let here = self.route.find(self.run.area_id.as_deref(), self.run.area_name.as_deref()).map(|a| (a.id.clone(), a.town, a.level));
        if self.x.boss_deaths.as_ref().is_some_and(|(id, _)| Some(id) != here.as_ref().map(|h| &h.0)) {
            self.x.boss_deaths = None;
        }
        if !self.on(hints::LEVEL_KEY) {
            return;
        }
        let town = here.as_ref().is_some_and(|h| h.1);
        let area_level = if self.run.area_level > 0 { self.run.area_level } else { here.and_then(|h| h.2).unwrap_or(0) };
        let lang = language(&self.dir);
        if let Some(text) = self.x.level_warn.check(self.run.level, area_level, town, now, &lang) {
            self.push_note(format!("ℹ️ {text}"), "info", 5_000, now);
        }
    }

    /// Such-Texte: the build's vendor text and the fixed ones, in the game's
    /// language (else the app's).
    pub fn searches_json(&self) -> serde_json::Value {
        let game = self.x.game_lang.clone().unwrap_or_else(|| language(&self.dir));
        // 2.1.54 (A5): the build's gems (and supports) in the game's language, the ones still to come first.
        let gems = self.picked_slug().and_then(|s| self.builds.get(s)).and_then(|b| {
            let level = self.run.level;
            let mut steps: Vec<&builds::GemStep> = b.gems.iter().collect();
            steps.sort_by_key(|st| (st.from < level, st.from));
            let name = |t: &route::Text| {
                let en = t.get("en").unwrap_or("");
                t.get(&game).filter(|n| game == "en" || *n != en).map(str::to_string).or_else(|| gems10::official(en, &game)).unwrap_or_else(|| en.to_string())
            };
            let names: Vec<String> = steps.iter().map(|st| name(st.support.as_ref().unwrap_or(&st.gem))).collect();
            searches::gems_text(&names)
        });
        json!({ "lang": language(&self.dir), "game": game, "items": searches::list(Some(self.vendor_text()), gems, &game) })
    }

    /// The vendor search for the build now, in the game's language (else
    /// the app's).
    /// 2.1.51c: the vendor search text shown everywhere (context line, the tile „Händler-Suche“): the build's,
    /// or the beginner's without one.
    pub fn vendor_line(&self) -> String {
        if self.picked_slug().is_some() {
            self.vendor_text()
        } else {
            context::beginner_search(&self.x.game_lang.clone().unwrap_or_else(|| language(&self.dir)))
        }
    }

    pub fn vendor_text(&self) -> String {
        let lang = self.x.game_lang.clone().unwrap_or_else(|| language(&self.dir));
        let chosen = self.picked_slug().and_then(|s| self.builds.get(s));
        let extra: serde_json::Value = serde_json::from_str(builds::EXTRA).unwrap_or_default();
        let cls = chosen.map(|b| b.cls.clone()).or_else(|| self.run.class.as_deref().and_then(builds::class_id).map(str::to_string)).unwrap_or_default();
        // 2.1.51c: loyd.gg's text for the build first – the page and the app say the same.
        if let Some(t) = chosen.and_then(|b| hints::site_search(&b.suchtext, &lang)) {
            return t;
        }
        let tags = hints::vendor_tags(&extra, chosen.map_or("", |b| b.slug.as_str()), &cls);
        hints::vendor_search(&tags, &lang)
    }

    /// The tree for the app's window (`node`: the passive to show).
    pub fn tree_url_at(&self, node: Option<&str>) -> Option<String> {
        let slug = self.picked_slug()?;
        // 2.4.0: the player's own build – its way goes along, behind the `#`.
        if ownbuild::is_own(slug) {
            let (who, b) = (self.run.character.as_deref().unwrap_or(""), self.builds.get(slug)?);
            let mut p = self.picks.get(who)?.builds.get(slug).cloned().unwrap_or_default();
            if let Some(seen) = self.passives.get(who) {
                passives::refresh(b, &mut p, seen);
            }
            return ownbuild::tree_url_app(b, &p, self.run.level, &language(&self.dir), node);
        }
        Some(builds::tree_url_app(slug, self.run.level, &language(&self.dir), node))
    }

    /// A buyer's whisper: on the list (newest first, a few at most).
    pub fn note_trade(&mut self, mut r: trade::Request) {
        if setting(&self.dir, trade::KEY).as_deref() == Some("false") || crate::loyd::remote::off("handel") {
            return;
        }
        self.x.trade_no += 1;
        r.id = self.x.trade_no;
        self.x.trades.insert(0, r);
        self.x.trades.truncate(trade::MAX);
    }

    /// The list for the trade window (old ones gone by themselves).
    pub fn trades_json(&mut self, now: i64) -> serde_json::Value {
        self.x.trades.retain(|r| now - r.at < trade::KEEP_MS);
        let on = |k: &str| setting(&self.dir, k).as_deref() != Some("false");
        let lang = language(&self.dir);
        json!({
            "lang": lang,
            "sound": on(trade::SOUND_KEY) && on("loyd.sound"),
            "vol": self.sound_json()["vol"],
            "list": self.x.trades.iter().map(|r| json!({
                "id": r.id, "buyer": r.buyer, "item": r.item, "price": trade::price_in(&r.price, &lang), "league": r.league, "tab": r.tab,
                "left": r.left, "top": r.top, "text": r.text, "at": r.at,
                "invite": trade::invite(r), "trade": trade::trade_with(r), "thanks": trade::thanks(r),
            })).collect::<Vec<_>>(),
        })
    }

    pub fn trade_do(&mut self, op: &str, id: u64) {
        match op {
            "hide" => self.x.trades.retain(|r| r.id != id),
            "all" => self.x.trades.clear(),
            _ => {}
        }
    }

    /// 2.4.0: an own build is picked.
    pub fn own_picked(&self) -> bool {
        self.picked_slug().is_some_and(ownbuild::is_own)
    }

    /// The build's passive tree on loyd.gg at the level now.
    pub fn tree_url(&self) -> Option<String> {
        let slug = self.picked_slug().filter(|s| !ownbuild::is_own(s))?;
        Some(builds::tree_url(slug, self.run.level, &language(&self.dir)))
    }
}

/// The price of the item just shown: asked in the background (one press,
/// one price), shown when it comes, if it is still the same item.
pub fn start_price(state: &Arc<Mutex<Poe2>>) {
    let (q, relaxed, seq, dir, league) = {
        let mut s = state.lock();
        if setting(&s.dir, price::KEY).as_deref() == Some("false") || crate::loyd::remote::off("preischeck") {
            // Switched off by loyd.gg (trade site trouble): say so; off in Settings: nothing.
            s.x.item_price = crate::loyd::remote::off("preischeck").then(|| json!({ "state": "none", "why": "paused" }));
            return;
        }
        let Some(item) = s.x.item_item.clone() else { return };
        // 2.1.48: asked already and on its way – a second click asks nothing.
        if s.x.item_price.as_ref().is_some_and(|p| p["state"] == "loading") {
            return;
        }
        let stats = s.item_stats.clone();
        // 2.1.49: the lines as the player set them.
        let asked = if s.x.price_filters.is_empty() { price::query_for(&item, &|l| stats.weight(l)) } else { price::query_with(&item, &s.x.price_filters) };
        match asked {
            Ok(q) => {
                s.x.item_price = Some(json!({ "state": "loading" }));
                // 2.1.48b: the looser search, asked only if this one finds nothing (same press).
                let relaxed = price::relaxed_for(&item, &|l| stats.weight(l), &|l| stats.explain(l, &item.lang, "en").map(|(k, _, _)| k));
                (q, relaxed, s.item_seq, s.dir.clone(), setting(&s.dir, price::LEAGUE_KEY))
            }
            Err(why) => {
                s.x.item_price = Some(json!({ "state": "none", "why": why }));
                return;
            }
        }
    };
    let state = state.clone();
    std::thread::Builder::new()
        .name("loyd-poe2-price".into())
        .spawn(move || {
            let ua = price::user_agent(env!("CARGO_PKG_VERSION"));
            let v = match price::league(&dir, league, &ua) {
                Ok(l) => {
                    let mut v = price::check(&q, relaxed.as_ref(), &l, &ua);
                    v["league"] = json!(l);
                    v
                }
                Err(e) if e.starts_with("wait:") => json!({ "state": "wait", "secs": e[5..].parse::<u64>().unwrap_or(30) }),
                Err(e) => {
                    crate::loyd::diag::line(&format!("poe2 price: no league ({e})"));
                    json!({ "state": "error" })
                }
            };
            let mut s = state.lock();
            if s.item_seq == seq {
                let lang = language(&s.dir);
                // 2.1.48: a wait is said ("Preis in 12 s"), never asked again by itself.
                let v = price::with_names(v, &lang);
                // "💎 Bester Fund" of the session: the dearest item priced.
                if v["state"] == "ok" {
                    let rank = price::rank(&v["typical"]);
                    let name = s.x.item_item.as_ref().map(|i| i.name.clone()).unwrap_or_default();
                    if let Some(sess) = s.session.as_mut() {
                        if sess.best_find.as_ref().is_none_or(|b| b["rank"].as_f64().unwrap_or(0.0) < rank) {
                            sess.best_find = Some(json!({ "rank": rank, "name": name, "amount": v["typical"]["amount"], "currency": v["typical"]["name"] }));
                        }
                    }
                }
                s.x.item_price = Some(v);
                s.item_seq += 1;
            }
        })
        .ok();
}

/// 2.1.48: the price key was pressed just now (taken: one press, one price).
pub fn price_key_pressed(now: i64) -> bool {
    PRICE_NEXT.lock().take().is_some_and(|at| now - at <= PRICE_KEY_MS)
}

/// 2.1.48 (Loyd): after an item was copied. The price key: its price is asked. Ctrl+C (the item
/// check): no request – the window offers "💰 Was ist das wert?" (or says why there is no price).
pub fn after_copy(state: &Arc<Mutex<Poe2>>, priced: bool) {
    // 2.1.49: the search's lines, ready to be changed before asking (nothing asked).
    {
        let mut s = state.lock();
        let stats = s.item_stats.clone();
        s.x.price_filters = s.x.item_item.as_ref().filter(|i| i.rarity == items::Rarity::Rare && !i.unidentified).map(|i| price::filters_for(i, &|l| stats.weight(l))).unwrap_or_default();
    }
    if priced {
        start_price(state);
        return;
    }
    let mut s = state.lock();
    s.x.item_price = s.price_offer();
    s.item_seq += 1;
}

/// The item window closes after this long without the pointer on it.
pub const ITEM_IDLE_MS: i64 = 8_000;

fn inside_rect(c: (i32, i32), r: (i32, i32, i32, i32)) -> bool {
    c.0 >= r.0 && c.1 >= r.1 && c.0 < r.2 && c.1 < r.3
}

/// The pointer went well away from where it was (220 px), and not towards
/// the window (going there to read it keeps it open).
pub fn moved_away(from: (i32, i32), to: (i32, i32), r: (i32, i32, i32, i32)) -> bool {
    let d = |a: (i32, i32), b: (i32, i32)| (((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) as f64).sqrt();
    let to_rect = |c: (i32, i32)| d(c, (c.0.clamp(r.0, r.2), c.1.clamp(r.1, r.3)));
    d(from, to) > 220.0 && to_rect(to) >= to_rect(from) - 40.0
}

/// The item check's key: Ctrl+C to PoE2 (the game copies the item under the
/// mouse, its own function). Only with PoE2 in front; one press, one copy.
#[cfg(windows)]
fn send_copy() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL};
    if !crate::loyd::games::poe2_in_front() {
        return;
    }
    let key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } },
    };
    let c = VIRTUAL_KEY(0x43);
    COPY_SENT.store(crate::clock::now_ms(), std::sync::atomic::Ordering::SeqCst);
    let inputs = [key(VK_CONTROL, false), key(c, false), key(c, true), key(VK_CONTROL, true)];
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
}

#[cfg(not(windows))]
fn send_copy() {}

const FEATURES_LABEL: &str = "loyd-features";

/// "Was kann die App?": a large window of its own (about half the screen),
/// with a title bar to move and size it; its place and size are kept.
fn features_window(app: &tauri::AppHandle, port: u16, dir: &Path, game: &str) {
    use tauri::Manager;
    if game == "#drag" || game == "#close" {
        if let Some(w) = app.get_webview_window(FEATURES_LABEL) {
            if game == "#close" {
                let _ = w.hide();
            } else {
                let keep = dir.join("features-window.json");
                std::thread::spawn(move || {
                    drag_follow(&w, None);
                    if let (Ok(p), Ok(s)) = (w.outer_position(), w.inner_size()) {
                        let _ = crate::atomic_file::write(&keep, format!("[{},{},{},{}]", p.x, p.y, s.width, s.height).as_bytes());
                    }
                });
            }
        }
        return;
    }
    let Ok(url) = format!("http://127.0.0.1:{port}/panel?mode=features&g={game}").parse::<tauri::Url>() else { return };
    if let Some(w) = app.get_webview_window(FEATURES_LABEL) {
        let _ = w.navigate(url);
        let _ = w.unminimize();
        // Beside the card when it shows (2.1.34), its size as kept.
        place_beside_card(app, &w);
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let kept: Option<(i32, i32, u32, u32)> = read_json(&dir.join("features-window.json"));
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, FEATURES_LABEL, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
    .title("loyd.gg Overlay – Was kann die App?")
    .decorations(false)
    .shadow(true)
    .inner_size(1000.0, 720.0)
    .min_inner_size(560.0, 420.0)
    .resizable(true)
    .center()
    .visible(false)
    .build();
    let w = match built {
        Ok(w) => w,
        Err(e) => {
            crate::loyd::diag::line(&format!("features window: not created: {e}"));
            return;
        }
    };
    // Kept place and size, when on a screen; else half the screen it is on.
    let screens: Vec<(i32, i32, i32, i32)> = w.available_monitors().unwrap_or_default().iter()
        .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).collect();
    match kept {
        Some((x, y, cw, ch)) if place_on_screen(Some((x, y)), &screens) == (x, y) => {
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
            let _ = w.set_size(tauri::PhysicalSize::new(cw, ch));
        }
        _ => {
            if let Ok(Some(m)) = w.current_monitor() {
                let (mw, mh) = (m.size().width as f64, m.size().height as f64);
                let (fw, fh) = ((mw * 0.55).max(560.0), (mh * 0.78).max(420.0));
                let _ = w.set_size(tauri::PhysicalSize::new(fw as u32, fh as u32));
                let _ = w.set_position(tauri::PhysicalPosition::new(m.position().x + ((mw - fw) / 2.0) as i32, m.position().y + ((mh - fh) / 2.0) as i32));
            }
        }
    }
    // Beside the card when it shows (2.1.34).
    place_beside_card(app, &w);
    let keep = dir.join("features-window.json");
    let w2 = w.clone();
    w.on_window_event(move |e| {
        if matches!(e, tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)) {
            if let (Ok(p), Ok(s)) = (w2.outer_position(), w2.inner_size()) {
                if s.width > 0 && s.height > 0 {
                    let _ = crate::atomic_file::write(&keep, format!("[{},{},{},{}]", p.x, p.y, s.width, s.height).as_bytes());
                }
            }
        }
    });
    let _ = w.show();
    let _ = w.set_focus();
}

const PANEL_LABEL: &str = "loyd-panel";

/// Umbau: the controls' width (logical px).
pub const CONTROLS_W: f64 = 336.0;

/// Umbau: the controls at the right edge of the game's screen, 12 px from the edges, its whole height.
/// Spieltest k (Loyd: „Das Panel gehört ganz nach rechts, nicht in die Mitte“): back at the right edge; the boxes whose
/// place lies under it stand left of it while it is open (`places::aside`, `parts::relayout`) – so it covers none.
fn dock_right(w: &tauri::WebviewWindow) {
    let m = parts::game_monitor(w).or_else(|| w.current_monitor().ok().flatten());
    let Some(m) = m else { return };
    let f = m.scale_factor().max(0.5);
    let (sw, sh) = (m.size().width as f64 / f, m.size().height as f64 / f);
    let (x, y, lh) = controls_place(sw, sh);
    let _ = w.set_size(tauri::LogicalSize::new(CONTROLS_W, lh));
    let _ = w.set_position(tauri::PhysicalPosition::new(m.position().x + (x * f).round() as i32, m.position().y + (y * f).round() as i32));
}

/// Where the controls stand on a screen `sw`×`sh` (logical px): x, y, height – at the right edge, 12 px in.
pub fn controls_place(sw: f64, sh: f64) -> (f64, f64, f64) {
    ((sw - CONTROLS_W - 12.0).max(0.0), 12.0, (sh - 24.0).max(360.0))
}

/// Spieltest k (Loyd: „Rechtsklick auf den runden loyd.gg-Knopf öffnet UND schließt das Panel (wie ‚Fertig‘). Alt+E und
/// Esc schließen es ebenfalls.“): the controls closed as by „Fertig“ – the edit mode ends (locked again), the boxes go
/// back to their places, the panel goes.
fn controls_done(app: &tauri::AppHandle) {
    if let Some(state) = STATE.get() {
        {
            let mut s = state.lock();
            s.x.layout.edit = false;
            s.x.layout.gear = None;
            s.x.layout.locked = true;
            let dir = s.dir_path().to_path_buf();
            s.x.layout.save(&dir);
            s.dirty = true;
        }
        let (app, state) = (app.clone(), state.clone());
        std::thread::spawn(move || parts::relayout(&app, &state));
    }
    if let Some(open) = crate::loyd::guide::PANEL.get() {
        open(None);
    }
}

/// Whether the controls are open (the edit mode runs only while they are).
fn controls_open() -> bool {
    STATE.get().is_some_and(|s| s.lock().x.layout.edit)
}

#[cfg(test)]
mod controls_tests {
    use super::*;

    /// Spieltest n: the hint at the top middle covers no overlay of any set on any screen; its words in three
    /// languages with the player's inventory key (not K), short.
    #[test]
    fn the_hint_covers_no_overlay() {
        for set in parts::SETS {
            let mut l = parts::Layout { preset: "pro".into(), ..Default::default() };
            l.apply_set(set);
            let on: Vec<&'static str> = parts::PARTS.iter().copied().filter(|p| l.is_on(p)).collect();
            for (sw, sh, dpi) in [(1920.0, 1080.0, 1.0), (1536.0, 864.0, 1.25), (1280.0, 720.0, 1.5), (2560.0, 1440.0, 1.0), (2048.0, 1152.0, 1.25), (3840.0, 2160.0, 1.0)] {
                for (kind, form) in [("pane", false), ("who", false), ("who", true)] {
                let want = note_size(Some(kind), form).unwrap();
                let (hx, hy) = hint_place(want, (0.0, 0.0, sw, sh), 1.0);
                let (hw, hh) = hint_size(want, sh);
                let hint = (hx as f64, hy as f64, hw, hh);
                // Spieltest o: at the top, in the area name's place and the figure's below it (no overlay there).
                let name = places::zone(&places::KEEP_OUT[1], sw, sh);
                let figure = places::zone(&places::KEEP_OUT[2], sw, sh);
                assert!(hint.0 >= figure.0 && hint.0 + hw <= figure.0 + figure.2 && hint.1 >= name.1 && hint.1 + hh <= figure.1 + figure.3, "{sw}×{sh}: in the free places");
                assert!(kind == "who" || hint.1 + hh <= (0.09 * sh).max(110.0) && hw <= 440.0, "{sw}×{sh}: small and high – it covers few names around the figure");
                assert!(hint.1 + hh <= 230.0, "the question stands high too");
                let f = places::plan(&l, &on, sw, sh, places::first_scale(sh), dpi, &[]);
                for (p, (bx, by, bh)) in &f.places {
                    let bw = if *p == parts::KNOB { *bh } else { l.width(p) * f.scale };
                    assert!(!places::hit(hint, (*bx, *by, bw, *bh)), "{set} {sw}×{sh}: the hint over {p}");
                }
                }
            }
        }
        for (lang, key, waypoint) in [("de", "? Strg –", "Wegpunkt"), ("en", "? Ctrl –", "waypoint"), ("fr", "? Ctrl –", "point de passage")] {
            let (t, never) = pane_hint(lang);
            // Spieltest p/r: one line at 440 px (measured with Edge: DE 409, EN 381, FR 412 px wide); the waypoint, only Ctrl.
            assert!(t.contains(key) && t.contains(waypoint) && t.chars().count() <= 56 && !never.is_empty(), "{lang}: {t}");
        }
    }

    /// Spieltest k (Loyd: „Panel ganz rechts; Kästen, deren Platz darunter liegt, solange links daneben“): the controls
    /// at the right edge, wholly on the screen; every box of any set on any screen whose place lies under them stands
    /// left of them – over no other box, on the screen; the others stay.
    #[test]
    fn the_controls_cover_no_overlay() {
        for set in parts::SETS {
            let mut l = parts::Layout { preset: "pro".into(), ..Default::default() };
            l.apply_set(set);
            let on: Vec<&'static str> = parts::PARTS.iter().copied().filter(|p| l.is_on(p)).collect();
            for (sw, sh, dpi) in [(1920.0, 1080.0, 1.0), (1536.0, 864.0, 1.25), (1280.0, 720.0, 1.5), (2560.0, 1440.0, 1.0), (2048.0, 1152.0, 1.25), (3840.0, 2160.0, 1.0)] {
                let (x, y, h) = controls_place(sw, sh);
                assert!(x >= 0.0 && y >= 0.0 && x + CONTROLS_W <= sw && y + h <= sh, "{set} {sw}: on the screen");
                assert!(x + CONTROLS_W > sw - 20.0, "{set} {sw}: at the right edge");
                let panel = (x, y, CONTROLS_W, h);
                let f = places::plan(&l, &on, sw, sh, places::first_scale(sh), dpi, &[]);
                let boxes: Vec<(&str, (f64, f64, f64, f64))> = f
                    .places
                    .iter()
                    .map(|(p, (bx, by, bh))| (*p, (*bx, *by, if *p == parts::KNOB { *bh } else { l.width(p) * f.scale }, *bh)))
                    .collect();
                let moved = places::aside(&boxes, panel, sw, sh, places::gap(sw));
                let now: Vec<(&str, (f64, f64, f64, f64))> = boxes
                    .iter()
                    .map(|(p, r)| (*p, moved.iter().find(|m| m.0 == *p).map_or(*r, |m| (m.1 .0, m.1 .1, r.2, r.3))))
                    .collect();
                for (i, (p, r)) in now.iter().enumerate() {
                    assert!(!places::hit(panel, *r), "{set} {sw}×{sh}: the controls over {p}");
                    assert!(r.0 >= 0.0 && r.1 >= 0.0 && r.0 + r.2 <= sw + 0.5 && r.1 + r.3 <= sh + 0.5, "{set} {sw}×{sh}: {p} on the screen");
                    for (j, (q, o)) in now.iter().enumerate().skip(i + 1) {
                        // Two sharing one place (the endgame with a campaign one – never both shown) stay together.
                        if boxes[i].1 == boxes[j].1 && r == o {
                            continue;
                        }
                        assert!(!places::hit(*r, *o), "{set} {sw}×{sh}: {p} over {q} (beside the controls)");
                    }
                }
            }
        }
    }
}

/// Our dark window (guide.rs): opened on a path of the server, moved, or
/// hidden (None).
fn panel(app: &tauri::AppHandle, port: u16, path: Option<&str>) {
    use tauri::Manager;
    let w = app.get_webview_window(PANEL_LABEL);
    match path {
        None => {
            if let Some(w) = w {
                let _ = w.hide();
            }
            if game_running() {
                focus_game();
            }
        }
        Some("drag") => {
            if let Some(w) = w {
                std::thread::spawn(move || drag_follow(&w, None));
            }
        }
        Some(p) if p.starts_with("size:") => {
            // "size:<h>" or "size:<h>x<w>" ("Karte anpassen" is wider).
            let (h, wd) = p["size:".len()..].split_once('x').map_or((&p["size:".len()..], "560"), |(h, w)| (h, w));
            if let (Some(w), Ok(h), Ok(wd)) = (w, h.parse::<f64>(), wd.parse::<f64>()) {
                let h = h.clamp(180.0, max_height(&w));
                let _ = w.set_size(tauri::LogicalSize::new(wd.clamp(400.0, 900.0), h));
                // 2.1.51b (TEST-51: „mindestens 10 Zeichen“ pushed „Senden“ below the screen): grown, it
                // moves up so its buttons stay on the screen.
                if let (Ok(p), Some(m)) = (w.outer_position(), w.current_monitor().ok().flatten()) {
                    let wa = m.work_area();
                    let y = onto_screen(p.y, (h * m.scale_factor()).round() as i32, wa.position.y, wa.position.y + wa.size.height as i32);
                    if y != p.y {
                        let _ = w.set_position(tauri::PhysicalPosition::new(p.x, y));
                    }
                }
                // Its own size known just after opening: beside the card again (2.1.34).
                if PANEL_OPENED.lock().is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                    place_beside_card(app, &w);
                }
            }
        }
        Some(p) => {
            let Ok(url) = format!("http://127.0.0.1:{port}{p}").parse::<tauri::Url>() else { return };
            *PANEL_OPENED.lock() = Some(Instant::now());
            // Umbau: the overlay controls – narrow, at the right edge of the game's screen, its full height.
            let controls = p.starts_with("/control");
            if let Some(w) = w {
                if controls {
                    dock_right(&w);
                } else {
                    let _ = w.set_size(tauri::LogicalSize::new(560.0, 480.0));
                    place_beside_card(app, &w);
                }
                let _ = w.navigate(url);
                let _ = w.show();
                // It takes the keyboard (Esc, scrolling) until ×, Esc or a click into the game.
                let _ = w.set_focus();
                return;
            }
            // created once: looked up at the top of this function (`w`), made only when there is none.
            let built = crate::platform::window::share_process(
                tauri::WebviewWindowBuilder::new(app, PANEL_LABEL, tauri::WebviewUrl::External(url)),
                crate::platform::ProcessGroup::Plugins,
            )
            .title("loyd.gg Overlay")
            .inner_size(560.0, 480.0)
            .decorations(false)
            // Umbau: the controls are slightly see-through (the other pages paint their own background).
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .center()
            .focused(true)
            .build();
            match built {
                Ok(w) if controls => dock_right(&w),
                Ok(w) => place_beside_card(app, &w),
                Err(e) => crate::loyd::diag::line(&format!("panel window: not created: {e}")),
            }
        }
    }
}

#[cfg(test)]
mod launch_tests {
    use super::*;

    /// 2.1.43 (launch day, PoE2 1.0): whatever the log says – new acts 5–6, Oriath and league
    /// areas, ids of a new shape, the German, English and French client, a changed format,
    /// broken bytes, a line of 200 000 characters, thousands of random lines – the app takes it:
    /// no panic, the state still reads, an unknown area is just "unknown", the build goes on.
    #[test]
    fn launch_day_lines_never_break_the_app() {
        let mut p = Poe2::for_test();
        p.route = route::Route::from_json(route::BUILT_IN_ROUTE, &serde_json::from_str(route::BUILT_IN_FIELDS).unwrap()).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.picks.insert("Lyra".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let pats = p.patterns.clone();
        let now = 1_797_040_000_000_i64;
        let l = |m: &str| format!("2026/12/11 20:00:00 123456 abc [INFO Client 1] {m}");
        let mut lines: Vec<String> = vec![
            l("Generating level 1 area \"G1_1\" with seed 1"),
            l(": Lyra (Hexe) hat Stufe 2 erreicht."),
            l("[SCENE] Set Source [Der Strand der Verbannten]"),
            // New acts and areas of 1.0 (ids not in our data yet), cruel, league, endgame, odd shapes.
            l("Generating level 45 area \"G5_1\" with seed 9"),
            l("[SCENE] Set Source [Unbekanntes neues Gebiet]"),
            l("Generating level 52 area \"G6_town\" with seed 9"),
            l("Generating level 55 area \"C_G5_3\" with seed 9"),
            l("Generating level 30 area \"Oriath_Docks_1\" with seed 9"),
            l("Generating level 40 area \"League_Conquerors_Siege\" with seed 9"),
            l("Generating level 65 area \"MapNewOne\" with seed 9"),
            l("Generating level 1 area \"\" with seed 9"),
            l("Generating level 99999999999 area \"G1_2\" with seed 9"),
            l("Generating level -3 area \"G1_2\" with seed 9"),
            l("Generating level 12 area \"G9999999999999999999_1\" with seed 9"),
            l("Generiere Stufe 12 Gebiet \"G2_1\" mit Seed 9"),
            // The three clients' level ups and deaths, a class 1.0 brings, odd names.
            l(": Lyra (Abyssal Lich) is now level 30"),
            l(": Lyra (Duellant) a atteint le niveau 31."),
            l(": Zoë (Schatten) hat Stufe 4 erreicht."),
            l(": Lyra wurde getötet."),
            l(": Lyra has been slain."),
            l(": Lyra (Hexe) hat Stufe erreicht."),
            l(": (Hexe) hat Stufe 3 erreicht."),
            l("#Lyra: Generating level 1 area \"G1_1\" with seed 1"),
            l("@From Käufer: Hi, I would like to buy your Item listed for 5 divine in Conquerors of Wraeclast (stash tab \"x\"; position: left 1, top 2)"),
            // A changed format and broken lines.
            "Generating level 3 area \"G1_3\" with seed 1".to_string(),
            "2026/12/11".to_string(),
            "".to_string(),
            "]] [[ ] [".to_string(),
            String::from_utf8_lossy(b"2026/12/11 20:00:00 1 a [INFO Client 1] \xff\xfe Generating level 2 area \"G1_\xc3\" with").to_string(),
            l(&"x".repeat(200_000)),
            l(&"ü€😀".repeat(5_000)),
            "***** LOG FILE OPENING *****".to_string(),
        ];
        // Thousands of random lines from pieces of real ones (a fixed seed: the same each run).
        let parts = ["Generating level ", "area \"", "G5_", "G6_", "town", "\" with seed ", ": Lyra (", "Hexe", ") hat Stufe ", " erreicht.", "[SCENE] Set Source [", "]", " [INFO Client 1] ", "2026/12/11 20:", "äöü", "\"", "(", ")", "12", ": ", "#", "is now level ", "wurde getötet."];
        let mut seed: u64 = 41;
        for _ in 0..20_000 {
            let mut s = String::new();
            for _ in 0..(seed % 9 + 1) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                s.push_str(parts[(seed >> 33) as usize % parts.len()]);
            }
            lines.push(s);
        }
        for (i, line) in lines.iter().enumerate() {
            let _ = p.take_line(&pats, line, now + i as i64);
            if i % 2_000 == 0 {
                assert!(p.state_json(now + i as i64).is_object(), "the state reads after line {i}");
            }
        }
        let st = p.state_json(now + lines.len() as i64);
        assert!(st.is_object());
        // An unknown area: the area reads as such, no act invented, the build still has its next steps.
        let mut q = Poe2::for_test();
        q.route = p.route.clone();
        q.builds = p.builds.clone();
        q.picks = p.picks.clone();
        for m in ["Generating level 1 area \"G1_1\" with seed 1", ": Lyra (Hexe) hat Stufe 7 erreicht.", "Generating level 44 area \"Totally_New_Area_1\" with seed 2"] {
            q.take_line(&pats, &l(m), now);
        }
        assert_eq!(q.run.area_id.as_deref(), Some("Totally_New_Area_1"));
        assert_eq!(q.run.act, 1, "no act made up for an area of unknown kind");
        let st = q.state_json(now);
        assert!(st["build"].is_object(), "the build goes on: {}", st["build"]);
        // A new act's area (1.0): its act from the id, the route says "folgt" instead of failing.
        q.take_line(&pats, &l("Generating level 50 area \"G5_1\" with seed 2"), now);
        assert_eq!(q.run.act, 5);
        assert!(q.state_json(now).is_object());
    }

    /// 2.1.43: a changed log format followed from loyd.gg (poe2-patterns-loydgg.json) without an app
    /// update; a copy by hand wins; a broken or incomplete file is never used.
    #[test]
    fn line_shapes_from_loyd_gg() {
        let dir = std::env::temp_dir().join(format!("loyd-poe2-patterns-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(patterns_usable(&Patterns::default_set()));
        let mut v: serde_json::Value = serde_json::from_str(include_str!("../../../../src/data/poe2/patterns.json")).unwrap();
        v["area"] = json!("Creating level {level} zone \"{area}\" seed {seed}");
        std::fs::write(dir.join(PATTERNS_LOYDGG), v.to_string()).unwrap();
        let p = load_patterns(&dir);
        assert_eq!(parser::parse_line(&p, "2026/12/11 20:00:00 1 a [INFO Client 1] Creating level 50 zone \"G5_1\" seed 3"), Some(parser::Event::Area { id: "G5_1".into(), level: 50 }));
        // Broken or without the area line: the shipped shapes stay.
        std::fs::write(dir.join(PATTERNS_LOYDGG), "{ kaputt").unwrap();
        assert_eq!(load_patterns(&dir).area, Patterns::default_set().area);
        v["area"] = json!("Creating zone");
        std::fs::write(dir.join(PATTERNS_LOYDGG), v.to_string()).unwrap();
        assert_eq!(load_patterns(&dir).area, Patterns::default_set().area);
        // A copy by hand wins over loyd.gg's.
        let mut hand = v.clone();
        hand["area"] = json!("Hand {level} \"{area}\"");
        std::fs::write(dir.join("poe2-patterns.json"), hand.to_string()).unwrap();
        assert_eq!(load_patterns(&dir).area, "Hand {level} \"{area}\"");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.4.0: the app closed right after a character switch – the time of both is on the disk at once, not with the
    /// loop's next saving two seconds later (then up to that much of the old one's time, or the new one's run, was gone).
    #[test]
    fn a_switch_loses_no_time_when_the_app_closes_at_once() {
        let mut p = Poe2::for_test();
        // Its own folder: tests at the same time share the usual one, and another one's run lay in the file now and then.
        p.dir = p.dir.join("eigen-wechsel");
        std::fs::create_dir_all(&p.dir).unwrap();
        let read = |p: &Poe2, f: &str| std::fs::read_to_string(p.dir.join(f)).unwrap_or_default();
        p.switch_to(Some("Schatti"));
        p.run.level = 30;
        p.run.active_ms = 3_600_000;
        p.dirty = true;
        p.save();
        // 1.7 s played since the loop saved last, not yet written; the other one has two hours.
        p.run.active_ms += 1_700;
        p.x.others.insert("Duelli".into(), run::Run { character: Some("Duelli".into()), level: 14, active_ms: 7_200_000, ..Default::default() });
        p.switch_to(Some("Duelli"));
        // Closed now: only the files count.
        let now: run::Run = serde_json::from_str(&read(&p, "poe2-run.json")).unwrap();
        let others: std::collections::BTreeMap<String, run::Run> = serde_json::from_str(&read(&p, OTHERS)).unwrap();
        assert_eq!((now.character.as_deref(), now.active_ms, now.level), (Some("Duelli"), 7_200_000, 14));
        assert_eq!((others["Schatti"].active_ms, others["Schatti"].level), (3_601_700, 30));
        assert!(!others.contains_key("Duelli"), "nobody twice");
        // And back: nobody's time gone.
        p.run.active_ms += 900;
        p.switch_to(Some("Schatti"));
        let others: std::collections::BTreeMap<String, run::Run> = serde_json::from_str(&read(&p, OTHERS)).unwrap();
        assert_eq!(others["Duelli"].active_ms, 7_200_900);
        assert_eq!(serde_json::from_str::<run::Run>(&read(&p, "poe2-run.json")).unwrap().active_ms, 3_601_700);
        // What came after the last saving goes to the disk when the app closes (app.rs).
        assert!(include_str!("../../app.rs").contains("tauri::RunEvent::Exit => {\n                crate::loyd::poe2::save_at_exit();"));
    }

    /// 2.1.51 (TikTok: „Erst Shadow gespielt, dann auf Duelist umgestiegen – oben nur das alte vom Shadow“): the
    /// character switch is known at the login (its first area), not at the next level up; each keeps its build.
    #[test]
    fn a_character_switch_is_known_at_the_login() {
        let mut p = Poe2::for_test();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        let area = |p: &mut Poe2, id: &str, level: u32, at: i64| { p.apply_event(&parser::Event::Area { id: id.into(), level }, at, true); };
        let select = |p: &mut Poe2, at: i64| { p.apply_event(&parser::Event::CharSelect, at, true); };
        // Shadow played (level 30, last in the act 2 town).
        p.switch_to(Some("Schatti"));
        p.run.class = Some("Shadow".into());
        p.run.level = 30;
        area(&mut p, "G2_town", 32, 1_000);
        area(&mut p, "G2_6", 33, 2_000);
        p.picks.insert("Schatti".into(), builds::Pick { slug: Some("trap-infiltrator".into()), ..Default::default() });
        // The Duelist, known from before (last in the act 1 town).
        p.x.others.insert("Duelli".into(), run::Run { character: Some("Duelli".into()), class: Some("Duelist".into()), level: 14, area_id: Some("G1_town".into()), town: Some("G1_town".into()), area_level: 15, ..Default::default() });
        // Back to the selection, the Duelist logs in: asked (2.3.1), he stands first – one click.
        select(&mut p, 3_000);
        area(&mut p, "G1_town", 15, 4_000);
        assert!(p.run.character.is_none() && p.who_note(4_000) == Some("who") && p.who_names()[0].0 == "Duelli");
        p.pick_char(Some("Duelli"), 4_500);
        assert_eq!((p.run.character.as_deref(), p.run.class.as_deref()), (Some("Duelli"), Some("Duelist")));
        assert!(p.x.others.contains_key("Schatti"), "the Shadow kept with its build");
        // His build is not the Shadow's: the picker, by his class.
        p.build_picker = true;
        let b = p.build_json("de");
        let slugs: Vec<&str> = b["builds"].as_array().unwrap().iter().filter_map(|x| x["slug"].as_str()).collect();
        assert!(slugs.contains(&"cyclone-master-at-arms") && !slugs.contains(&"trap-infiltrator"), "{slugs:?}");
        assert_eq!(b["canAll"], true, "„Alle Klassen anzeigen“ always there");
        p.build_do("pickall", "");
        let all: Vec<String> = p.build_json("de")["builds"].as_array().unwrap().iter().filter_map(|x| x["slug"].as_str().map(str::to_string)).collect();
        assert!(all.len() > slugs.len() && all.iter().any(|s| s == "volcano-oracle") && p.builds.get(&all[0]).is_some_and(|b| b.cls == "duelist"), "every class, his first");
        // 2.1.52b: grouped by class and Ascendancy, each group under its heading once.
        let groups: Vec<String> = p.build_json("de")["builds"].as_array().unwrap().iter().filter_map(|x| x["group"].as_str().map(str::to_string)).collect();
        assert_eq!(groups.len(), all.len());
        let mut seen: Vec<&String> = Vec::new();
        for (i, g) in groups.iter().enumerate() {
            if i == 0 || groups[i - 1] != *g {
                assert!(!seen.contains(&g), "{g} twice: {groups:?}");
                seen.push(g);
            }
        }
        assert!(groups.iter().any(|g| g == "Schatten · Assassine") && groups[0].starts_with("Duellant · "), "{groups:?}");
        // 2.1.53 (TEST-53: „SCHATTEN · INFILTRATOR“ over „… · Spion“): the game's German name, everywhere the same.
        assert!(groups.iter().any(|g| g == "Schatten · Spion") && !groups.iter().any(|g| g.contains("Infiltrator")), "{groups:?}");
        assert_eq!(builds::class_id("Spion"), Some("shadow"));
        p.build_do("picker", "");
        // And back to the Shadow (its town): its own build again – two characters in turn.
        select(&mut p, 5_000);
        area(&mut p, "G2_town", 32, 6_000);
        assert_eq!(p.who_names()[0].0, "Schatti");
        p.pick_char(Some("Schatti"), 6_500);
        assert_eq!(p.run.character.as_deref(), Some("Schatti"));
        assert_eq!(p.picks.get("Schatti").and_then(|x| x.slug.as_deref()), Some("trap-infiltrator"));
        select(&mut p, 7_000);
        area(&mut p, "G1_town", 15, 8_000);
        p.pick_char(Some("Duelli"), 8_500);
        assert_eq!(p.run.character.as_deref(), Some("Duelli"));
        // The same place again: he stands first.
        select(&mut p, 9_000);
        area(&mut p, "G1_town", 15, 10_000);
        assert_eq!(p.who_names()[0].0, "Duelli");
        // Somewhere none of them was: not known yet – never silently the one before; all builds to pick.
        select(&mut p, 11_000);
        area(&mut p, "G3_town", 45, 12_000);
        assert_eq!((p.run.character.as_deref(), p.run.class.as_deref()), (None, None));
        // Its first level up names it (an existing one: back to it).
        p.apply_event(&parser::Event::LevelUp { name: "Duelli".into(), class: "Duelist".into(), level: 15 }, 13_000, true);
        assert_eq!(p.run.character.as_deref(), Some("Duelli"));
    }

    /// 2.1.51b (TEST-51: „Das schicken wir mit“ – Loyd is one person, „wir“ sounds like a team): no
    /// „wir“, „we“, „nous“ (or „uns“, „our“, „notre“ …) in any text the app shows, in any language.
    #[test]
    fn no_we_in_the_texts() {
        let files = [
            ("panel.html", include_str!("../panel.html")),
            ("page.html", include_str!("page.html")),
            ("item.html", include_str!("item.html")),
            ("tour.html", include_str!("tour.html")),
            ("tree.html", include_str!("tree.html")),
            ("trade.html", include_str!("trade.html")),
            ("callout.html", include_str!("callout.html")),
            ("tips.js", include_str!("../tips.js")),
            ("start.html", include_str!("../start.html")),
            ("hub.html", include_str!("../hub.html")),
            ("recap.js", include_str!("../recap.js")),
            ("buildfile.rs", include_str!("buildfile.rs")),
        ];
        let words = ["wir", "uns", "unser", "unsere", "unseren", "unserer", "unserem", "we", "we’ll", "we'll", "we’re", "we're", "our", "us", "nous", "notre", "nos"];
        for (f, src) in files {
            for (i, line) in src.lines().enumerate() {
                let t = line.trim_start();
                if t.starts_with("//") || t.starts_with('*') || t.starts_with("/*") || t.starts_with("<!--") || t.starts_with("assert") {
                    continue;
                }
                for (k, lit) in line.split('"').enumerate() {
                    if k % 2 == 0 || !lit.contains(' ') {
                        continue;
                    }
                    // French „quelques-uns“ (loyd.gg's support box) is no German „uns“.
                    let lit = lit.replace("quelques-uns", "quelques");
                    for w in lit.split(|c: char| !c.is_alphanumeric() && c != '’' && c != '\'') {
                        assert!(!words.contains(&w.to_lowercase().as_str()), "{f}:{}: „{lit}“", i + 1);
                    }
                }
            }
        }
    }

    /// 2.1.51b (TEST-51): a report says the area one reads and its id, and the look as chosen.
    #[test]
    fn the_build_button_is_never_silent() {
        // Meldung 14.12. 18:28 (2.1.52, Zikkurat-Lager, Stufe 34, kein Build): „der Knopf funktioniert gar nicht“.
        // The app did not know the character yet (no level up in the log since it started): the build window
        // showed „Build wählen“, the press ended at `let Some(who) = …character … else return`.
        let pats = Patterns::default_set();
        let mut p = Poe2::for_test();
        p.dir = p.dir.join("eigen-buildknopf");
        let _ = std::fs::create_dir_all(&p.dir);
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        let area = |t: &str, lv: u32, id: &str| format!("2026/12/14 {t} 123456 abcd1234 [DEBUG Client 4242] Generating level {lv} area \"{id}\" with seed 9");
        p.take_line(&pats, &area("18:20:00", 34, "G3_town"), 1_000);
        assert!(p.run.character.is_none(), "the character not known yet");
        // The press: the picker opens.
        p.build_do("picker", "");
        let v = p.build_json("de");
        assert_eq!(v["picking"], true, "„Build wählen“ opens the list: {v}");
        assert!(v["builds"].as_array().is_some_and(|b| !b.is_empty()));
        p.build_do("pick", "trap-infiltrator");
        assert_eq!(p.picks[""].slug.as_deref(), Some("trap-infiltrator"), "kept until the name is known");
        assert!(p.build_json("de")["slug"] == "trap-infiltrator", "the card shows it");
        // The report says the build.
        assert_eq!(p.report_info("2.1.52")["build"], "trap-infiltrator");
        // The next level up names the character: the build goes with it.
        p.take_line(&pats, "2026/12/14 18:25:00 123456 abcd1234 [INFO Client 4242] : Gikgi (Schatten) hat Stufe 35 erreicht.", 2_000);
        assert_eq!(p.run.character.as_deref(), Some("Gikgi"));
        assert_eq!(p.picks.get("Gikgi").and_then(|x| x.slug.as_deref()), Some("trap-infiltrator"));
        assert!(!p.picks.contains_key(""));
        // No build picked: „keiner“ in the report.
        let mut q = Poe2::for_test();
        q.dir = p.dir.clone();
        q.builds = p.builds.clone();
        q.run.character = Some("Neu".into());
        assert_eq!(q.report_info("2.1.52")["build"], "keiner");
        // The Build-Begleiter switched off and the build window shows „Build wählen“: the press switches it on.
        q.x.build_on_now = false;
        q.build_do("picker", "");
        assert!(q.build_on() && q.build_json("de")["picking"] == true);
        // The page: the build window without a build always offers the picker (and it reaches the server).
        let page = include_str!("page.html");
        assert!(page.contains("data-bdo=\"picker\" data-tip=\"buildPick\"") && page.contains("else if (b.dataset.bdo) await call(`/poe2/build?do=${b.dataset.bdo}`);"));
    }

    /// 2.1.53 (Gikgantis, Nachtrag: also ✨ Funktionen → „Passivbaum“ did nothing): every button that needs a build –
    /// the tree (tile, card, F6), the guide, „Im Spiel anzeigen“, „Build wählen“ – opens the build list with a note
    /// when there is none: the character not known yet, none picked, or the Build-Begleiter switched off.
    #[test]
    fn every_build_button_without_a_build_opens_the_list_with_a_note() {
        let mut p = Poe2::for_test();
        p.dir = p.dir.join("eigen-buildnoetig");
        let _ = std::fs::create_dir_all(&p.dir);
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        // No character, no build: no tree, no guide – the list instead.
        assert!(p.tree_url_at(None).is_none() && p.build_url().is_none());
        p.need_build();
        let v = p.build_json("de");
        assert_eq!(v["picking"], true, "{v}");
        assert!(p.notes.iter().any(|n| n.0 == "🧙 Wähle zuerst deinen Build – dann geht das."), "{:?}", p.notes);
        assert!(p.x.layout.json()["on"]["build"] != false, "the build box shown");
        // Picked (no name yet): the tree is there.
        p.build_do("pick", "minion-army-infernalist");
        assert!(p.tree_url_at(None).is_some() && p.build_url().is_some());
        // The Build-Begleiter off (build_json hides everything): the press switches it on and says so.
        let mut q = Poe2::for_test();
        q.dir = p.dir.clone();
        q.builds = p.builds.clone();
        q.run.character = Some("Neu".into());
        q.need_build();
        assert!(q.build_on() && q.build_json("de")["picking"] == true);
        // Every way in.
        let server = include_str!("server.rs");
        assert!(server.contains("Some(url) => super::open_in_browser(&url),\n                            None => s.need_build(),") || server.contains("Some(url) => super::open_in_browser(&url),\r\n                            None => s.need_build(),"), "the guide");
        assert_eq!(server.matches("None => s.need_build(),").count(), 2, "the guide and the tree");
        assert!(server.contains("state.lock().need_build();"), "„Im Spiel anzeigen“");
        assert!(include_str!("wins.rs").contains("s.need_build();"), "F6");
        assert!(include_str!("../panel.html").contains("const treeOpen = () => call(\"/poe2/build?do=tree\");"), "the tile „Passivbaum“");
    }

    #[test]
    fn a_report_says_the_area_and_the_look_as_chosen() {
        assert_eq!(report_area("Die Ardura-Karawane", "G2_town"), "Die Ardura-Karawane (G2_town)");
        assert_eq!((report_area("", "G2_town").as_str(), report_area("Lager", "").as_str()), ("G2_town", "Lager"));
        assert_eq!((report_mode(true, "pro"), report_mode(false, "pro"), report_mode(false, "simple"), report_mode(false, "card")), ("Einfach", "Alles", "Einfach", "Karte"));
        // A window grown below the screen moves up (its buttons stay visible), never above the top.
        assert_eq!(onto_screen(700, 500, 0, 1040), 540);
        assert_eq!(onto_screen(100, 500, 0, 1040), 100);
        assert_eq!(onto_screen(100, 1500, 0, 1040), 0);
        let panel = include_str!("../panel.html");
        assert!(panel.contains("modes: { Alles: \"Alles\", Einfach: \"Einfach\", Karte: \"Karte\" }"));
    }

    /// 2.3.1 (report #46: a witch with a sceptre, simple view): the weapons are kept without an answer, and the item check
    /// compares with the right hand – also for a minion build.
    #[test]
    fn weapons_are_kept_and_compared_with_the_right_hand() {
        let now = crate::clock::now_ms();
        let it = |class: &str, name: &str, line: &str| format!("Gegenstandsklasse: {class}\nSeltenheit: Selten\n{name}\nX\n--------\nGegenstandsstufe: 30\n--------\n{line}\n");
        let wand = it("Zauberstäbe", "Alter Stab", "+1 zu Stufe aller Zauberfertigkeiten");
        let sceptre = it("Zepter", "Altes Zepter", "Kreaturen verursachen 20% mehr Schaden");
        let focus = it("Fokusse", "Alter Fokus", "+20 zu maximalem Leben");
        let shield = it("Schilde", "Alter Schild", "+20 zu maximalem Leben");
        let (bow, quiver) = (it("Bögen", "Alter Bogen", "+20 zu maximalem Leben"), it("Köcher", "Alter Köcher", "+20 zu maximalem Leben"));
        let staff = it("Stäbe", "Alter Zweihänder", "+20 zu maximalem Leben");
        let fresh = |minion: bool| {
            let mut p = Poe2::for_test();
            p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
            p.run.character = Some("Me".into());
            if minion {
                p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
                p.build_do("pick", "minion-army-infernalist");
            }
            p.gear_setup_do("start", now);
            p
        };
        let name = |p: &Poe2, key: &str| p.x.worn.get("Me").and_then(|m| m.get(key)).and_then(|t| items::parse(t)).map(|i| i.name);
        // No question is answered at all; every pair in both orders ends up in set I, each piece in its hand.
        for (main, off) in [(&wand, &sceptre), (&sceptre, &focus), (&sceptre, &shield), (&bow, &quiver)] {
            for pair in [[main, off], [off, main]] {
                let mut p = fresh(false);
                for t in pair {
                    assert!(!p.note_clipboard(t), "no item window during the setup");
                }
                let want = |t: &str| items::parse(t).map(|i| i.name);
                assert_eq!((name(&p, "set1:main"), name(&p, "set1:off")), (want(main), want(off)));
                assert_eq!(p.gear_kept(), 2, "nothing in set II");
            }
        }
        // A two-hander after them: set I is taken – kept in set II at once, and asked.
        let mut p = fresh(false);
        for t in [&wand, &sceptre, &staff] {
            p.note_clipboard(t);
        }
        assert_eq!(name(&p, "set2:main").as_deref(), Some("Alter Zweihänder"), "kept without an answer");
        assert_eq!(p.state_json(now)["gearSetup"]["ask"]["kind"], "weapon");
        // „Set I“: the two sets change places, nothing is lost.
        p.gear_setup_do("set1", now);
        assert_eq!((name(&p, "set1:main").as_deref(), name(&p, "set2:main").as_deref(), name(&p, "set2:off").as_deref()), (Some("Alter Zweihänder"), Some("Alter Stab"), Some("Altes Zepter")));
        assert!(p.state_json(now)["gearSetup"]["ask"].is_null());
        // „Doch Set II?“ on a single weapon, and back.
        let mut p = fresh(false);
        p.note_clipboard(&sceptre);
        p.gear_setup_do("other", now);
        assert_eq!((name(&p, "set1:main"), name(&p, "set2:main").as_deref()), (None, Some("Altes Zepter")));
        p.gear_setup_do("other", now);
        assert_eq!((name(&p, "set1:main").as_deref(), name(&p, "set2:main")), (Some("Altes Zepter"), None));
        // Two rings on the wrong hands: they change over.
        let (r1, r2) = (it("Ringe", "Eins", "+5 zu maximalem Leben"), it("Ringe", "Zwei", "+6 zu maximalem Leben"));
        p.note_clipboard(&r1);
        p.note_clipboard(&r2);
        assert_eq!((name(&p, "ringe#1").as_deref(), name(&p, "ringe#2").as_deref()), (Some("Eins"), Some("Zwei")));
        p.gear_setup_do("other", now);
        assert_eq!((name(&p, "ringe#1").as_deref(), name(&p, "ringe#2").as_deref()), (Some("Zwei"), Some("Eins")));
        // Afterwards, for a minion build: a new sceptre against the old sceptre, a new wand against the old wand, a new
        // focus against the old focus – with the sceptre in the main hand no „you need the sceptre there“.
        let better = |t: &str| t.replace("Alte", "Neue").replace("+20 zu max", "+40 zu max").replace("20% mehr", "30% mehr");
        for (pair, new, against) in [
            ([&wand, &sceptre], &sceptre, "Altes Zepter"),
            ([&sceptre, &wand], &sceptre, "Altes Zepter"),
            ([&sceptre, &wand], &wand, "Alter Stab"),
            ([&sceptre, &focus], &sceptre, "Altes Zepter"),
            ([&sceptre, &focus], &focus, "Alter Fokus"),
            ([&sceptre, &shield], &shield, "Alter Schild"),
            ([&wand, &focus], &sceptre, "Alter Fokus"),
        ] {
            let mut p = fresh(true);
            for t in pair {
                p.note_clipboard(t);
            }
            p.gear_setup_do("stop", now);
            assert!(p.note_clipboard(&better(new)), "the item check is back at once");
            let c = p.item_card().unwrap();
            assert_eq!(c["worn"]["names"], json!([against]), "{new}");
            assert!(c["worn"]["compare"].is_object() && c["offNeeds"].is_null(), "{new}: {}", c["worn"]);
        }
        // A focus where the build's sceptre is in the off hand: still a clear no.
        let mut p = fresh(true);
        p.note_clipboard(&wand);
        p.note_clipboard(&sceptre);
        p.gear_setup_do("stop", now);
        p.note_clipboard(&focus);
        assert_eq!(p.item_card().unwrap()["offNeeds"], "sceptre");
    }

    /// 2.3.1 (report #43): „Mal ist der Item-Check da, dann will ich die Rüstung einfügen und dann kann ich kein Item mehr
    /// abrufen“ – this very order, in the simple view.
    #[test]
    fn report_43_the_item_check_comes_back() {
        let mut p = Poe2::for_test();
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.run.character = Some("Me".into());
        p.x.layout.apply_set("beginner");
        assert!(p.x.layout.is_lean() || p.x.layout.mode() == Some("simple"));
        assert!(!p.x.layout.is_on("notes"), "the simple view has no notes overlay: the setup was invisible there");
        let now = crate::clock::now_ms();
        let body = "Gegenstandsklasse: Körperrüstungen\nSeltenheit: Selten\nWams\nX\n--------\nGegenstandsstufe: 30\n--------\n+20 zu maximalem Leben\n";
        // The item check works …
        assert!(p.note_clipboard(body));
        assert!(p.note_kind_now(now) != Some("setup"));
        // … „Ausrüstung einrichten“, one piece, and then away from it.
        p.gear_setup_do("start", now);
        assert!(!p.note_clipboard(body), "taken by the setup: no item window");
        assert_eq!(p.note_kind_now(now), Some("setup"), "and the game says why, in every view");
        let v = p.callout_json(now);
        assert!(v["head"].as_str().unwrap().contains("Item-Check"), "{v}");
        assert!(v["buttons"].as_array().unwrap().iter().any(|b| b["op"] == "stop" && b["t"] == "Einrichten beenden"), "{v}");
        // „Einrichten beenden“: the next Ctrl+C brings the window, and it is said.
        p.gear_setup_do("stop", now);
        let now = crate::clock::now_ms();
        assert!(p.callout_json(now)["ok"] == true);
        assert!(p.note_clipboard(body));
        // Forgotten: said all three minutes long; after them the item check is back by itself.
        p.gear_setup_do("start", now - gearsetup::IDLE_END_MS + 2_000);
        assert_eq!(p.note_kind_now(now), Some("setup"));
        p.gear_setup_do("start", now - gearsetup::IDLE_END_MS - gearsetup::OVER_SHOWN_MS);
        assert!(p.note_kind_now(now) != Some("setup"));
        assert!(p.note_clipboard(body), "never silent for good");
        // Its page knows the buttons and the small line.
        let c = include_str!("callout.html");
        assert!(c.contains("id=\"nh\"") && c.contains("b.dataset.op = x.op"));
    }

    /// 2.1.51: „Ausrüstung in 1 Minute einrichten“. 2.1.51b (TEST-51): any order – the place from the
    /// class, a question only for a ring or a weapon, „Trage nichts“ frees a place still empty,
    /// afterwards the item check compares with the real piece.
    #[test]
    fn gear_setup_in_any_order() {
        let mut p = Poe2::for_test();
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.run.character = Some("Me".into());
        let helm = "Gegenstandsklasse: Helme\nSeltenheit: Selten\nGeisterhaube\nSeidenkapuze\n--------\nEnergieschild: 30\n--------\nGegenstandsstufe: 30\n--------\n+20 zu maximalem Leben\n";
        let ring = "Gegenstandsklasse: Ringe\nSeltenheit: Selten\nHimmlische Spule\nEisenring\n--------\nGegenstandsstufe: 7\n--------\n+16 zu maximalem Leben\n+9% zu Feuerwiderstand\n";
        let now = crate::clock::now_ms();
        assert!(p.state_json(now)["gearOffer"].is_boolean());
        p.gear_setup_do("start", now);
        assert_eq!(p.state_json(now)["gearSetup"]["slots"][0]["s"], "empty");
        assert_eq!(p.state_json(now)["gearOffer"], false, "no offer while it runs");
        // A ring first (Loyd's „Das passt nicht hierher“). 2.3.1: kept on the left hand at once – „Doch rechter Ring?“.
        assert!(!p.note_clipboard(ring), "no item window during the setup");
        let st = p.state_json(now)["gearSetup"].clone();
        assert_eq!((st["auto"].as_str(), st["saved"]["name"].as_str(), p.gear_kept(), st["ask"].is_null()), (Some("ring1"), Some("Himmlische Spule"), 1, true));
        p.gear_setup_do("other", now);
        assert_eq!(p.gear_kept(), 1);
        assert!(p.x.worn["Me"].keys().any(|k| k.ends_with("#2")), "right ring kept");
        assert_eq!(p.state_json(now)["gearSetup"]["slots"][7]["s"], "kept");
        // The helmet: its place from its class, no question.
        assert!(!p.note_clipboard(helm));
        let st = p.state_json(now)["gearSetup"].clone();
        assert_eq!((st["slots"][0]["s"].as_str(), st["saved"]["name"].as_str(), st["ask"].is_null()), (Some("kept"), Some("Geisterhaube"), true));
        // The same ring again: no question, it is the right one.
        assert!(!p.note_clipboard(ring));
        assert!(p.state_json(now)["gearSetup"]["ask"].is_null());
        // A wand: set I or II?
        let wand = "Gegenstandsklasse: Zauberstäbe\nSeltenheit: Selten\nDu kannst diesen Gegenstand nicht benutzen. Seine Eigenschaften werden ignoriert.\nDüsterer Stab\nZauberstab der Asche\n--------\nGegenstandsstufe: 22\n--------\n+1 zu Stufe aller Zauberfertigkeiten\n";
        assert!(!p.note_clipboard(wand));
        assert!(p.x.worn["Me"].contains_key("set1:main") && p.state_json(now)["gearSetup"]["auto"] == "set1", "2.3.1: kept in set I at once");
        p.gear_setup_do("other", now);
        assert!(!p.x.worn["Me"].contains_key("set1:main"));
        assert!(p.x.worn["Me"].contains_key("set2:main"));
        assert_eq!(p.state_json(now)["gearSetup"]["saved"]["name"], "Düsterer Stab", "never the game's warning line");
        // Something not worn: said, nothing kept.
        assert!(!p.note_clipboard("Gegenstandsklasse: Stapelbare Währung\nSeltenheit: Währung\nSphäre der Verwandlung\n--------\nStapelgröße: 1/20\n"));
        assert_eq!(p.state_json(now)["gearSetup"]["notGear"], true);
        // „Trage nichts“ at the first place still empty (after a while): the body armour.
        assert_eq!(p.state_json(now + gearsetup::MISSING_IDLE_MS + 60_000)["gearSetup"]["missing"], "body");
        p.gear_setup_do("nothing", now);
        assert_eq!(p.state_json(now)["gearSetup"]["slots"][1]["s"], "nothing");
        p.gear_setup_do("stop", now);
        assert!(p.state_json(now)["gearSetup"].is_null());
        // After it, a copy is an item check again – compared with the kept helmet.
        assert!(p.note_clipboard(helm));
        assert_eq!(p.item_json()["item"]["worn"]["same"], true, "the same piece as kept");
        // The three ways in: the card's offer, „Meine Ausrüstung“, the item window with a free place.
        assert!(include_str!("page.html").contains("gearGo: \"start\""));
        assert!(include_str!("../panel.html").contains("call(\"/poe2/gearsetup?do=start\")"));
        assert!(include_str!("item.html").contains("if (w.empty && (s.gearKept || 0) < 3)"));
    }

    /// 2.1.50 NACHTEST 4, 5, 7: "Mehr" open or folded by default; an empty place asked honestly; the
    /// first start's questions never taken over by the loot filter's dialog.
    #[test]
    fn nachtest_details_verdict_and_first_start() {
        // 4: the player's choice first; folded only in a new install's Einfach.
        assert!(!details_open(None) && !details_open(Some("false")) && details_open(Some("true")), "folded until opened");
        let page = include_str!("item.html");
        // 50b-2: the whole width, as large and bold as the verdict line on top, in gold.
        assert!(page.contains(".dtog { display: block; width: 100%; margin-top: 8px; border: 1.5px solid rgba(240, 200, 105, .75); background: rgba(240, 200, 105, .15); color: #f3dc9a; border-radius: 9px; font: 800 15px/1.3"));
        assert!(page.contains(".top1 { margin: 5px 0 2px; padding: 7px 10px; border-radius: 9px; border: 1.5px solid var(--line); font: 800 15px/1.3"), "the verdict line: the same size");
        assert!(page.contains("moreOpen: \"▾ Mehr anzeigen: {l}\"") && page.contains("moreCraft: \"Crafting\""));
        // 50b-3: a hidden box never shows as an empty frame; 50b-6: the bar in gold.
        assert!(page.contains("[hidden] { display: none !important; }") && page.contains("::-webkit-scrollbar-thumb { background: rgba(240, 200, 105, .65)"));
        assert!(include_str!("mod.rs").contains("m.work_area().size.height as f64 / m.scale_factor().max(0.5) * 0.92"));
        // 5: nothing saved for the place – a question, not "Anlegen – der Platz ist frei"; not twice.
        assert!(page.contains("if (r.head === \"wearEmpty\") return [\"ask\", \"? \" + t.topAsk, fitWord(s, t)];"));
        assert!(page.contains("topAsk: \"Für diesen Platz kenne ich dein Item noch nicht\""));
        assert!(page.contains("if (it.cut) box.append(el(\"b\", \"\", head));"), "the details: the reason only");
        // 7: the loot filter's dialog waits for the three questions (they share the panel window);
        // 50b-4: and for the tour after them – never two at once.
        assert!(first_start_busy(true, false) && first_start_busy(false, true) && !first_start_busy(false, false));
        let dir = std::env::temp_dir().join(format!("loyd-50b4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut g = crate::loyd::guide::Guide::new(Some(&dir), "2.1.50");
        assert!(g.setup_due() && first_start_busy(g.setup_due(), g.tour_due().is_some()), "new install: the questions");
        g.set_setup(false);
        assert!(g.tour_due().is_some() && first_start_busy(g.setup_due(), g.tour_due().is_some()), "then the tour – the filter still waits");
        g.tour_skip();
        assert!(!first_start_busy(g.setup_due(), g.tour_due().is_some()), "tour over: now the filter");
        let _ = std::fs::remove_dir_all(&dir);
        let src = include_str!("mod.rs");
        assert!(src.contains("if game_running() && !filter_auto && !crate::loyd::remote::off(\"filter\") && !setup_open() {"));
    }

    /// 2.1.37: progress per character. A new character starts at zero at once,
    /// the old one comes back with its own when it plays again; a party member
    /// never takes over.
    #[test]
    fn each_character_keeps_its_own_progress() {
        let mut p = Poe2::for_test();
        let start = (p.patterns.start.area.clone(), p.patterns.start.area_level);
        let lv = |name: &str, level: u32| parser::Event::LevelUp { name: name.into(), class: "Hexe".into(), level };
        p.apply_event(&lv("Alte", 20), 1_000, true);
        p.run.level = 20;
        p.progress.set("Alte", "G1_1-s1", true);
        assert_eq!(p.run.character.as_deref(), Some("Alte"));
        // A party member levels: still you.
        p.apply_event(&lv("Fremder", 21), 2_000, true);
        assert_eq!(p.run.character.as_deref(), Some("Alte"));
        // A new character's first area: fresh at once, no name yet.
        p.x.joined.insert("Freundin".into());
        p.apply_event(&parser::Event::Area { id: start.0.clone(), level: start.1 }, 3_000, true);
        assert_eq!(p.run.character, None);
        assert_eq!(p.state_json(3_000)["count"]["done"], 0, "the old one's ticks are not shown");
        assert_eq!(p.state_json(3_000)["unnamed"], false, "no log in the test");
        p.check("G1_1-s2", true);
        // The friend in the party levels first: not you.
        p.apply_event(&lv("Freundin", 2), 4_000, true);
        assert_eq!(p.run.character, None);
        p.apply_event(&lv("Neue", 2), 5_000, true);
        assert_eq!(p.run.character.as_deref(), Some("Neue"));
        assert!(p.progress.done("Neue", "G1_1-s2"), "ticked before the name: hers");
        assert!(!p.progress.done("Neue", "G1_1-s1"));
        assert_eq!(p.x.others["Alte"].level, 20);
        assert_eq!(p.own_characters(), vec!["Alte".to_string(), "Neue".to_string()]);
        // Back to the old one: its run and progress come back.
        p.apply_event(&lv("Alte", 21), 6_000, true);
        assert_eq!(p.run.character.as_deref(), Some("Alte"));
        assert_eq!(p.run.level, 21);
        assert!(p.progress.done("Alte", "G1_1-s1"));
        assert_eq!(p.x.others["Neue"].level, 2);
        // By hand, and "Neu starten" for the one playing.
        p.switch_to(Some("Neue"));
        assert_eq!(p.run.character.as_deref(), Some("Neue"));
        p.restart_progress();
        assert!(!p.progress.done("Neue", "G1_1-s2"));
        assert!(p.progress.done("Alte", "G1_1-s1"), "the other one keeps its own");
    }

    /// TEST-29: the item window opened past the screen's edge and on the right
    /// (where the inventory is): now always whole, and on the left half.
    #[test]
    fn the_item_window_is_whole_and_on_the_left_half() {
        let screen = (0, 0, 2560, 1440);
        // 2.1.37c: the left third (the middle with the character stays free).
        assert_eq!(item_spot((2300, 1300), (340, 600), screen), (2560 / 3 - 340, 1440 - 600));
        assert_eq!(item_spot((-50, -20), (340, 600), screen), (0, 0));
        assert_eq!(item_spot((400, 200), (340, 600), screen), (400, 200), "fine as it is");
        assert_eq!(item_spot((400, 200), (340, 600), (0, 0, 1920, 1080)).0, 640 - 340, "Full HD: within the left third");
        // Taller than the screen: from the top, as much as fits.
        assert_eq!(item_spot((10, 500), (340, 2000), (0, 0, 1920, 1080)).1, 0);
        // A second monitor on the right: its own left third.
        assert_eq!(item_spot((2300, 100), (340, 600), (1920, 0, 2560, 1440)), (2300, 100));
        assert_eq!(item_spot((4300, 100), (340, 600), (1920, 0, 2560, 1440)).0, 1920 + 2560 / 3 - 340);
    }

    /// TEST-51b (Loyd, 14.12. 04:14–04:42, the whole time in the caravan, Alt+Tab for six minutes): the
    /// clock ran from 3:59 to 31:30. The run saved by the test before had no `areaAt`, the log read back at
    /// the start set none (only a live area did) and every character switch of that read-back dropped it –
    /// without it the town's three minutes never applied. Played again here as it happened: the saved
    /// file, the log's own lines read back at the start, then half an hour of live lines in town.
    #[test]
    fn half_an_hour_in_the_caravan_after_a_start_counts_three_minutes() {
        let line = |m: u32, s: u32, rest: &str| format!("2026/12/14 04:{m:02}:{s:02} 123456 abcd1234 [INFO Client 4242] {rest}");
        let area = |m: u32, s: u32, lv: u32, id: &str| format!("2026/12/14 04:{m:02}:{s:02} 123456 abcd1234 [DEBUG Client 4242] Generating level {lv} area \"{id}\" with seed 2914417341");
        let saved = r#"{"character":"Hexenkind","class":"Infernalistin","level":28,"act":2,"cruel":false,
            "areaId":"G2_town","areaName":"Die Ardura-Karawane","areaLevel":32,"town":"G2_town","deaths":0,
            "startedAt":1797209901000,"pausedAt":null,"pausedTotal":0,"splits":[],"activeMs":239000,"lastAt":null,
            "actAreas":{"2":{"G2_2":0,"G2_town":29000}},"measuredFrom":3,"measuredSince":1797209901000}"#;
        let pats = Patterns::default_set();
        for read_back in [true, false] {
            let mut p = Poe2::for_test();
            p.run = serde_json::from_str(saved).unwrap();
            assert_eq!(p.run.area_at, None, "a file from before 2.1.51b");
            let start = parser::line_time(&line(14, 0, "")).unwrap();
            if read_back {
                // The start (Erster Start nochmal: the app stays, the log is read back as at every start):
                // another character in between, back in the caravan – lines with switches as in the diagnosis.
                let history = [
                    "2026/12/14 01:20:00 ***** LOG FILE OPENING *****".to_string(),
                    line(0, 1, "Async connecting to mil.login.pathofexile2.com:21270"),
                    area(0, 5, 15, "G1_town"),
                    line(0, 9, ": Zweitfigur (Hexe) hat jetzt Stufe 2 erreicht!"),
                    line(1, 0, "Async connecting to mil.login.pathofexile2.com:21270"),
                    area(1, 4, 32, "G2_town"),
                    line(1, 30, ": Hexenkind (Infernalistin) hat jetzt Stufe 28 erreicht!"),
                    line(2, 0, "#Jemand: wts Kugel der Umwandlung"),
                ];
                p.x.in_menu = true;
                for e in history.iter().filter_map(|l| parser::parse_line(&pats, l)) {
                    p.apply_event(&e, start, false);
                }
                assert_eq!(p.run.area_id.as_deref(), Some("G2_town"));
                // 2.3.1: asked, and answered.
                assert!(p.x.who.ask);
                p.change_to(Some("Hexenkind"), start);
                p.who_known();
            }
            assert!(p.run.running(), "the clock from before runs");
            let before = p.run.elapsed(start);
            // 04:14–04:42 in town: chat, people coming and going – every 40 s a line, none for six minutes
            // (Alt+Tab to the Windows settings, the window without focus), no area change at all.
            for sec in (40..28 * 60).step_by(40).filter(|s| !(14 * 60..20 * 60).contains(s)) {
                let (m, s) = (14 + sec / 60, sec % 60);
                let text = if sec % 120 == 0 { ": Fremder hat das Gebiet betreten.".to_string() } else { format!("#Jemand{sec}: wtb Karte") };
                p.take_line(&pats, &line(m, s, &text), start + sec as i64 * 1_000);
            }
            let end = start + 28 * 60_000;
            let got = p.run.elapsed(end) - before;
            if read_back {
                assert!(got > 0 && got <= run::TOWN_MS, "read back: at most three minutes in the caravan, then the clock stands ({got} ms)");
            } else {
                assert_eq!(got, 0, "the moment it was entered unknown: nothing, never everything");
            }
            // Stadt → Stadt (live): a new visit, at most three minutes again.
            p.apply_event(&parser::Event::Area { id: "G2_town".into(), level: 32 }, end, true);
            for sec in (30..20 * 60).step_by(30) {
                p.take_line(&pats, &line(42 + sec / 60 % 18, sec % 60, "#Jemand: hi"), end + sec as i64 * 1_000);
            }
            assert_eq!(p.run.elapsed(end + 20 * 60_000) - before - got, run::TOWN_MS);
            // A character switch keeps the moment the town was entered.
            let at = p.run.area_at;
            p.switch_to(Some("Zweitfigur"));
            assert_eq!(p.run.area_at, at);
        }
    }

    /// 2.2.0 (Loyd, 18.12.: „Passivpunkt frei“ with „Fertigkeitspunkte: 0“): the log's passive lines move the
    /// build on, a point off the way is told, "free" is not said when the level's points are all spent.
    #[test]
    fn passive_lines_move_the_build_on() {
        let mut p = Poe2::for_test();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.x.build_on_now = true;
        p.switch_to(Some("Loydtwitchtv"));
        p.run.class = Some("Infernalistin".into());
        p.run.level = 3;
        p.picks.insert("Loydtwitchtv".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let pats = Patterns::default_set();
        let l = |m: &str| format!("2026/12/18 20:00:00 547257078 f4ab40f7 [INFO Client 28932] {m}");
        let b = p.builds.get("minion-army-infernalist").unwrap().clone();
        let next = |p: &Poe2| p.build_json("de")["node"]["key"].as_str().unwrap_or("").to_string();
        // Whose: the session's level up names him (the login names nobody).
        p.apply_event(&parser::parse_line(&pats, &l(": Loydtwitchtv (Infernalistin) hat Stufe 3 erreicht.")).unwrap(), 500, true);
        let first = next(&p);
        let n0 = first.strip_prefix("n:").unwrap().to_string();
        let id0 = passives::node_game_id(&n0).unwrap();
        let line = l(&format!("Successfully allocated passive skill id: {id0}, name: Erster Punkt"));
        let e = parser::parse_line(&pats, &line).unwrap();
        p.apply_event(&e, 1_000, true);
        assert_ne!(next(&p), first, "allocated: the next point");
        assert!(!p.notes.iter().any(|n| n.1 == "build" && n.0.contains("gehört nicht")), "on the way: no warning");
        let back = l(&format!("Successfully unallocated passive skill id: {id0}, name: Erster Punkt"));
        p.apply_event(&parser::parse_line(&pats, &back).unwrap(), 2_000, true);
        assert_eq!(next(&p), first, "taken back: that point again");
        // Off the way: told (with the game's name of it), not while reading back.
        let off = l("Successfully allocated passive skill id: minion_offence21_, name: Unbarmherzige Gefallene");
        let off_on_way = passives::on_way(&b, "minion_offence21_");
        p.apply_event(&parser::parse_line(&pats, &off).unwrap(), 3_000, true);
        assert_eq!(p.notes.iter().any(|n| n.0.contains("„Unbarmherzige Gefallene“ gehört nicht zu deinem Build")), !off_on_way);
        // 2.4.0: a real point far from the way – and one the app does not know (the campaign's rewards) says nothing.
        let quest = l("Successfully allocated passive skill id: quest_reward_unknown1, name: Uhtreds Segen");
        let told = p.notes.len();
        p.apply_event(&parser::parse_line(&pats, &quest).unwrap(), 3_400, true);
        assert_eq!(p.notes.len(), told, "a free reward is no point off the way");
        let deadeye = p.builds.get("lightning-arrow-deadeye").unwrap().clone();
        let others: Vec<String> = deadeye.nodes.iter().filter_map(|n| passives::node_game_id(&n.id)).filter(|i| !passives::on_way(&b, i)).collect();
        let far = l(&format!("Successfully allocated passive skill id: {}, name: Weit weg", others[0]));
        p.apply_event(&parser::parse_line(&pats, &far).unwrap(), 3_500, true);
        assert!(p.notes.iter().any(|n| n.0.contains("„Weit weg“ gehört nicht zu deinem Build")), "{:?}", p.notes);
        let n = p.notes.len();
        p.apply_event(&parser::parse_line(&pats, &l("Successfully allocated passive skill id: quest_reward_unknown2, name: Auch weg")).unwrap(), 3_600, false);
        assert_eq!(p.notes.len(), n, "read back: no warning");
        // Level 28 and 27 points seen: no „Passivpunkt frei“.
        p.run.level = 28;
        // 2.4.0: 19 rewards of the campaign take none of the 27 away.
        for i in 0..19 {
            p.apply_event(&parser::Event::Passive { id: format!("quest_reward_unknown{i}"), on: true, name: String::new() }, 4_000, false);
        }
        assert!(passives::may_be_free(p.passives.get("Loydtwitchtv"), 28), "the rewards are no points set");
        for id in others.iter().take(27) {
            p.apply_event(&parser::Event::Passive { id: id.clone(), on: true, name: String::new() }, 4_000, false);
        }
        assert_eq!(p.build_json("de")["node"]["free"], false);
        assert!(p.passives["Loydtwitchtv"].on.len() >= 27);
        // „Punkt X von Y“ and „Nächster Punkt“ from the same count: never past the next point.
        let v = p.build_json("de");
        assert!(v["progress"]["points"].as_u64().unwrap() <= v["node"]["point"].as_u64().unwrap(), "{} / {}", v["progress"], v["node"]);
    }

    /// 2.2.0 (Loyd, 19.12.: „Punkt 89 von 99“, „Aszendenz 3“ after 2.2.0i read back): only lines of the
    /// character's own sessions count – another character's session before, a session that names nobody,
    /// a respec; and the app started in the middle of a session (the points wait for the name).
    #[test]
    fn only_the_characters_own_sessions_count() {
        let mut p = Poe2::for_test();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.x.build_on_now = true;
        p.switch_to(Some("Loydtwitchtv"));
        p.run.class = Some("Infernalistin".into());
        p.run.level = 28;
        p.picks.insert("Loydtwitchtv".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let pats = Patterns::default_set();
        let l = |m: &str| format!("2026/12/18 20:00:00 547257078 f4ab40f7 [INFO Client 28932] {m}");
        let login = l("Async connecting to mil.login.pathofexile2.com:21270");
        let alloc = |id: &str| l(&format!("Successfully allocated passive skill id: {id}, name: x"));
        let unalloc = |id: &str| l(&format!("Successfully unallocated passive skill id: {id}, name: x"));
        let b = p.builds.get("minion-army-infernalist").unwrap().clone();
        let gid = |i: usize| passives::node_game_id(&b.nodes[i].id).unwrap();
        let asc = buildfile::asc_way(&b);
        let lines: Vec<String> = vec![
            // Another character's session: its level up, its points (even ours and Ascendancy ones).
            login.clone(), l(": Altchar (Hexe) hat Stufe 40 erreicht."), alloc(&gid(80)), alloc(&asc[4]), alloc(&asc[5]),
            // A session that names nobody: nothing counts.
            login.clone(), alloc(&gid(85)), alloc(&gid(86)),
            // His session, the points before his name: they wait, then count; a respec.
            login.clone(), alloc(&gid(0)), alloc(&gid(1)), alloc(&asc[0]), alloc(&asc[1]),
            l(": Loydtwitchtv (Infernalistin) hat Stufe 28 erreicht."),
            unalloc(&gid(1)), alloc(&gid(1)), unalloc(&gid(0)),
        ];
        for line in &lines {
            if let Some(e) = parser::parse_line(&pats, line) {
                p.apply_event(&e, 1_000, false);
            }
        }
        let seen = &p.passives["Loydtwitchtv"];
        assert_eq!(seen.on, std::collections::BTreeSet::from([gid(1), asc[0].clone(), asc[1].clone()]), "net, his only");
        assert!(seen.off.contains(&gid(0)));
        assert!(!p.passives.get("Altchar").is_some_and(|s| s.on.contains(&gid(85))), "the nameless session counts for nobody");
        let v = p.build_json("de");
        assert_eq!(v["asc"]["trial"], 2, "two Ascendancy points: trial 1 done, Aszendenz 2 next – {}", v["asc"]);
        assert!(v["progress"]["points"].as_u64().unwrap() < 80, "not „Punkt 89“: {}", v["progress"]);
        assert!(v["progress"]["points"].as_u64().unwrap() <= v["node"]["point"].as_u64().unwrap());
        // The app started in the middle of his session (first start): read back to the login, the name after.
        let mut q = Poe2::for_test();
        q.builds = p.builds.clone();
        q.x.build_on_now = true;
        q.switch_to(Some("Loydtwitchtv"));
        q.picks.insert("Loydtwitchtv".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let (older, found) = passives::since_login(&[lines[8..13].to_vec(), lines[..8].to_vec()]);
        assert!(found && older.len() == 4, "{older:?}");
        for line in &older {
            q.passive_session(&parser::parse_line(&pats, line).unwrap(), 1_000, false);
        }
        assert!(q.passives.get("Loydtwitchtv").is_none(), "still waiting for his name");
        for line in &lines[13..] {
            q.apply_event(&parser::parse_line(&pats, line).unwrap(), 2_000, false);
        }
        assert_eq!(q.passives["Loydtwitchtv"], p.passives["Loydtwitchtv"], "the same as read whole");
    }

    /// 2.2.0 (Loyd, 18.12.: „Jetzt Aszendenz holen: Prüfung der Sekhemas“ although his log said
    /// „: Loydtwitchtv (Infernalistin) hat Stufe 28 erreicht.“): the Ascendancy named in the log – no reminder.
    #[test]
    fn the_log_naming_the_ascendancy_means_trial_one_is_done() {
        let mut p = Poe2::for_test();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.x.build_on_now = true;
        p.switch_to(Some("Loydtwitchtv"));
        p.run.level = 28;
        p.run.act = 2;
        p.picks.insert("Loydtwitchtv".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        p.run.class = Some("Hexe".into());
        let v = p.build_json("de");
        assert_eq!(v["asc"]["due"], true, "the base class: the trial is still open: {}", v.to_string().chars().take(400).collect::<String>());
        assert_eq!(v["asc"]["trial"], 1);
        for name in ["Infernalistin", "Infernalist", "Infernaliste"] {
            p.run.class = Some(name.into());
            let v = p.build_json("de");
            // 2.2.0l: the reminder and its tick are the Trial of Chaos; the node named is the build's first not taken.
            assert_eq!(v["asc"]["key"], "a:2", "{name}: the Sekhemas done, the next is the Trial of Chaos");
            assert_eq!(v["asc"]["due"], false, "{name}: act 2, level 28 – not yet due");
        }
        p.run.act = 3;
        assert!(p.build_json("de")["asc"]["trialName"].as_str().is_some_and(|n| n.contains("Chaos")), "act 3: the second trial");
        // Read from the log at the start: the same line, the same result.
        let pats = Patterns::default_set();
        let line = "2026/12/18 20:00:00 1 2 [INFO Client 1] : Loydtwitchtv (Infernalistin) hat Stufe 28 erreicht.";
        assert!(matches!(newest_own(&pats, &[line.to_string()], &Default::default()), Found::Char { ref class, .. } if builds::is_ascendancy(class)));
    }

    /// Meldung 2 (14.12., 2.1.46, level 19): „Seit Beginn zeigt mir der Timer Akt 4 an … obwohl ich erst in
    /// Akt 2 bin. Ein Reset hat nichts gebracht.“ Played with real log lines: an older character's act-4 areas
    /// in the log read back at the first start put the new character's run in act 4 (the act only rises,
    /// a reset keeps it). Now the next area of the character's own act brings it back.
    #[test]
    fn act_four_for_a_level_19_character_comes_back_to_its_act() {
        let pats = Patterns::default_set();
        let line = |t: &str, rest: &str| format!("2026/12/14 {t} 123456 abcd1234 [INFO Client 4242] {rest}");
        let area = |t: &str, lv: u32, id: &str| format!("2026/12/14 {t} 123456 abcd1234 [DEBUG Client 4242] Generating level {lv} area \"{id}\" with seed 77");
        let mut p = Poe2::for_test();
        p.route = route::Route::from_json(route::BUILT_IN_ROUTE, &serde_json::from_str(route::BUILT_IN_FIELDS).unwrap()).unwrap();
        // The first start: the character found in the log (level 18); the log read back has an older
        // character's act 4 before the login – no level up of either between: act 4 for the new run.
        p.run.character = Some("Sandro".into());
        p.run.level = 18;
        p.run.class = Some("Hexe".into());
        let history = [
            "2026/12/10 20:00:00 ***** LOG FILE OPENING *****".to_string(),
            area("20:01:00", 47, "G4_1_1"),
            line("08:00:00", "Async connecting to mil.login.pathofexile2.com:21270"),
            area("08:01:00", 15, "G1_15"),
        ];
        p.x.in_menu = true;
        for e in history.iter().filter_map(|l| parser::parse_line(&pats, l)) {
            p.apply_event(&e, 1_000, false);
        }
        assert_eq!(p.run.act, 1, "its own area (act 1, level 15) brings a level-18 character back from act 4");
        // A run saved by 2.1.46 (act 4 already):
        p.run = serde_json::from_str(r#"{"character":"Sandro","class":"Hexe","level":18,"act":4,"areaId":"G1_15","areaLevel":15}"#).unwrap();
        // The run as 2.1.46 kept it (act 4), started, then a reset by hand.
        p.run.act = 4;
        p.run.auto_start(2_000);
        p.run.reset();
        p.run.auto_start(3_000);
        assert_eq!(p.run.act, 4, "a reset keeps the act");
        // Live: level 19, on into act 2.
        p.take_line(&pats, &line("08:10:00", ": Sandro (Hexe) hat Stufe 19 erreicht."), 10_000);
        assert_eq!(p.run.level, 19);
        p.take_line(&pats, &area("08:12:00", 16, "G2_1"), 20_000);
        assert_eq!(p.run.act, 2, "a level-19 character is never in act 4 (its areas from level 46)");
        assert!(p.run.splits.iter().all(|s| s.act < 2));
        assert_eq!(p.state_json(30_000)["actNow"]["act"], 2);
        assert_eq!(p.state_json(30_000)["actNow"]["partial"], true, "act 2 counts as measured in part");
        // A real way back stays: a level-50 character in act 4 going to act 1 for a reward is still in act 4.
        let mut q = Poe2::for_test();
        q.route = p.route.clone();
        q.run.character = Some("Alt".into());
        q.run.level = 50;
        q.run.act = 4;
        q.apply_event(&parser::Event::Area { id: "G1_4".into(), level: 6 }, 1_000, true);
        assert_eq!(q.run.act, 4, "back for a reward: still act 4");
    }

    /// Meldung 1 (14.12., 2.1.50) and NACHFOLGER-RUECKNAHME.md (loyd.gg 14.12. 13:40: four of the seven merged
    /// previews are own builds again; „Mein Venom-Strike-Shadow-Build wird nicht mehr angezeigt“). With loyd.gg's
    /// real builds.json: a successor only with the same main skill and Ascendancy; moving keeps the old slug as
    /// `vorher` and copies the progress; the old build back – back by itself with a note; a player 2.1.51 moved
    /// is asked once, never moved back silently; a slug that is gone never blocks; every build its own name.
    #[test]
    fn successors_only_for_the_same_build_and_old_builds_come_back() {
        let shadow = |p: &mut Poe2, slug: &str, before: Option<&str>| {
            p.run.character = Some("Schattenkind".into());
            p.run.class = Some("Schatten".into());
            p.run.level = 11;
            let mut pick = builds::Pick { slug: Some(slug.into()), before: before.map(str::to_string), ..Default::default() };
            pick.builds.insert(slug.into(), builds::Progress { trials_done: std::collections::BTreeSet::from([1]), ..Default::default() });
            p.picks.insert("Schattenkind".into(), pick);
        };
        let notes = |p: &Poe2| p.notes.iter().map(|n| n.0.clone()).collect::<Vec<_>>();
        // 1. The guard: the morning's seven `nachfolger` – only the three with the same skill and Ascendancy count.
        let mut morning: serde_json::Value = serde_json::from_str(builds::BUILT_IN).unwrap();
        morning["nachfolger"] = json!({ "duelist-master-at-arms-1-0": "cyclone-master-at-arms", "duelist-knight-1-0": "charged-slash-knight", "shadow-infiltrator-1-0": "trap-infiltrator",
            "shadow-assassin-1-0": "blade-of-night-assassin", "warrior-smith-shield-wall-1-0": "shield-wall-smith-of-kitava", "witch-lich-plants-1-0": "plants-lich", "huntress-ritualist-thorns-1-0": "thorns-ritualist" });
        let mut p = Poe2::for_test();
        p.dir = p.dir.join("eigen-nachfolger-0");
        let _ = std::fs::create_dir_all(&p.dir);
        p.builds = builds::Builds::parse(&morning.to_string(), &p.build_fields).unwrap();
        assert_eq!(p.builds.successors.keys().map(String::as_str).collect::<Vec<_>>(), ["duelist-master-at-arms-1-0", "warrior-smith-shield-wall-1-0", "witch-lich-plants-1-0"]);
        assert!(p.builds.get("shadow-assassin-1-0").is_some(), "Viper Strike is not Blade of Night: both shown");
        // The live file (13:40) says the same.
        let live = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        assert_eq!(live.successors, p.builds.successors);
        // 2. A true successor: moved, the old slug kept as „vorher“, the progress copied (not moved), a note.
        p.run.character = Some("Hexchen".into());
        let mut pick = builds::Pick { slug: Some("witch-lich-plants-1-0".into()), ..Default::default() };
        pick.builds.insert("witch-lich-plants-1-0".into(), builds::Progress { trials_done: std::collections::BTreeSet::from([1, 2]), ..Default::default() });
        p.picks.insert("Hexchen".into(), pick);
        assert_eq!(p.migrate_picks(1_000), 1);
        let h = &p.picks["Hexchen"];
        assert_eq!((h.slug.as_deref(), h.before.as_deref()), (Some("plants-lich"), Some("witch-lich-plants-1-0")));
        assert!(h.builds["plants-lich"].trials_done.len() == 2 && h.builds.contains_key("witch-lich-plants-1-0"), "copied, the old one kept");
        assert!(notes(&p).iter().any(|n| n.starts_with("✨ Dein Build heißt jetzt „")));
        assert_eq!(p.migrate_picks(2_000), 0, "once");
        // loyd.gg takes it back (no successor any more): back by itself, with its note.
        let mut back: serde_json::Value = serde_json::from_str(builds::BUILT_IN).unwrap();
        back["nachfolger"] = json!({});
        p.builds = builds::Builds::parse(&back.to_string(), &p.build_fields).unwrap();
        p.notes.clear();
        assert_eq!(p.migrate_picks(3_000), 1);
        let h = &p.picks["Hexchen"];
        assert_eq!((h.slug.as_deref(), h.before.as_deref()), (Some("witch-lich-plants-1-0"), None));
        assert!(notes(&p).iter().any(|n| n.starts_with("✨ Dein Build „") && n.ends_with("“ ist wieder da.")), "{:?}", notes(&p));
        // Picked by hand meanwhile: never moved back.
        let mut q = Poe2::for_test();
        q.dir = q.dir.join("eigen-nachfolger-1");
        let _ = std::fs::create_dir_all(&q.dir);
        q.builds = builds::Builds::parse(&morning.to_string(), &q.build_fields).unwrap();
        q.run.character = Some("Hexchen".into());
        q.picks.insert("Hexchen".into(), builds::Pick { slug: Some("witch-lich-plants-1-0".into()), ..Default::default() });
        q.migrate_picks(1_000);
        q.build_do("pick", "essence-drain-lich");
        assert_eq!(q.picks["Hexchen"].before, None);
        q.builds = builds::Builds::parse(&back.to_string(), &q.build_fields).unwrap();
        assert_eq!(q.migrate_picks(2_000), 0);
        assert_eq!(q.picks["Hexchen"].slug.as_deref(), Some("essence-drain-lich"));
        // 3. A player 2.1.51 moved (no „vorher“): asked once – „Zurück“ brings Vipernschlag back with a note.
        let mut r = Poe2::for_test();
        r.dir = r.dir.join("eigen-nachfolger-2");
        let _ = std::fs::create_dir_all(&r.dir);
        r.builds = live.clone();
        shadow(&mut r, "blade-of-night-assassin", None);
        assert_eq!(r.migrate_picks(1_000), 0, "never moved back silently");
        let v = r.state_json(1_000);
        assert_eq!(v["buildBack"]["old"], "shadow-assassin-1-0", "{}", v["buildBack"]);
        assert!(v["buildBack"]["oldTitle"].as_str().is_some_and(|t| t.contains("Vipernschlag")), "{}", v["buildBack"]);
        r.build_do("restore", "");
        let s = &r.picks["Schattenkind"];
        assert_eq!(s.slug.as_deref(), Some("shadow-assassin-1-0"));
        assert_eq!(s.builds["shadow-assassin-1-0"].trials_done.len(), 1, "its progress (moved by 2.1.51) back");
        assert!(notes(&r).iter().any(|n| n.contains("ist wieder da")));
        assert!(r.state_json(2_000)["buildBack"].is_null(), "asked once");
        // „Neuen behalten“: stays, never asked again.
        let mut k = Poe2::for_test();
        k.dir = k.dir.join("eigen-nachfolger-3");
        let _ = std::fs::create_dir_all(&k.dir);
        k.builds = live.clone();
        shadow(&mut k, "trap-infiltrator", None);
        assert_eq!(k.state_json(1_000)["buildBack"]["old"], "shadow-infiltrator-1-0");
        k.build_do("keepnew", "");
        assert_eq!(k.picks["Schattenkind"].slug.as_deref(), Some("trap-infiltrator"));
        assert!(k.state_json(2_000)["buildBack"].is_null());
        // Not one of the four: no question.
        let mut n = Poe2::for_test();
        n.dir = n.dir.join("eigen-nachfolger-4");
        let _ = std::fs::create_dir_all(&n.dir);
        n.builds = live.clone();
        shadow(&mut n, "blade-vortex-infiltrator", None);
        assert!(n.state_json(1_000)["buildBack"].is_null());
        let page = include_str!("page.html");
        assert!(page.contains("data-bdo=\"restore\"") && page.contains("data-bdo=\"keepnew\"") && page.matches("bBackQ: \"").count() == 3);
        // 4. A slug that is gone and has no successor: „Build wählen“ – choosing never blocked.
        n.picks.get_mut("Schattenkind").unwrap().slug = Some("gibt-es-nicht-mehr".into());
        assert_eq!(n.migrate_picks(3_000), 0);
        assert_eq!(n.build_json("de")["none"], true, "the card offers „Build wählen“");
        n.build_do("picker", "");
        assert_eq!(n.build_json("de")["picking"], true);
        n.build_do("pick", "shadow-assassin-1-0");
        assert_eq!(n.picks["Schattenkind"].slug.as_deref(), Some("shadow-assassin-1-0"));
        // 5. Every build listed its own name in the game's Build Planner (no „loyd Spion“ twice).
        for lang in ["de", "en", "fr"] {
            let mut names = std::collections::BTreeMap::new();
            for b in &live.builds {
                if let Some(other) = names.insert(buildfile::short_name(b, lang), b.slug.clone()) {
                    panic!("{lang}: „{}“ twice: {other} and {}", buildfile::short_name(b, lang), b.slug);
                }
            }
        }
    }

    /// 2.1.53 (Loyd: the vendor search text „für Anfänger unverständlich“): „🔎 Gute Items beim Händler finden“, the
    /// first time with three steps, after the copy „✓ Kopiert – jetzt beim Händler Strg+F, Strg+V“ (DE/EN/FR).
    #[test]
    fn the_vendor_line_explains_itself() {
        let page = include_str!("page.html");
        assert!(page.contains("ctxVendor: \"🔎 Gute Items beim Händler finden\""));
        assert_eq!(page.matches("ctxVendorSteps: [").count(), 3);
        assert!(page.contains("\"Alles, was leuchtet, passt zu deinem Build\"") && page.contains("ctxCopied: \"✓ Kopiert – jetzt beim Händler Strg+F, Strg+V\""));
        assert!(page.contains("const first = localStorage.getItem(\"loyd.poe2.vendorHowSeen\") !== \"1\";") && page.contains("localStorage.setItem(\"loyd.poe2.vendorHowSeen\", \"1\");"), "the steps until the first copy");
    }

    /// 2.1.53: „❤️ Loyd unterstützen“ – after a success in town it is the context line; never in a fight.
    #[test]
    fn the_support_line_after_a_success_in_town() {
        let mut p = Poe2::for_test();
        // 2.1.54: a folder of its own – the support state is kept per folder, and tests running at the same time in the
        // shared test folder changed it (red only in the full run).
        p.dir = std::env::temp_dir().join(format!("loyd-poe2-support-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p.dir);
        let _ = std::fs::create_dir_all(&p.dir);
        p.game_running = true;
        p.run.character = Some("Ich".into());
        // TEST-53: one piece kept – „Ausrüstung in 1 Minute einrichten?“ is due; the support line goes before it.
        p.x.worn.entry("Ich".into()).or_default().insert("helm".into(), "Item Class: Helmets\nRarity: Rare\nX\nIron Hat\n--------\nItem Level: 5\n".into());
        p.apply_event(&parser::Event::Area { id: "G1_2".into(), level: 3 }, 1_000, true);
        support::with(&p.dir.clone(), |s| *s = support::Support::default());
        support::with(&p.dir.clone(), |s| s.success(2_000));
        assert!(p.state_json(3_000)["support"].is_null(), "never in a fight");
        p.apply_event(&parser::Event::Area { id: "G1_town".into(), level: 15 }, 4_000, true);
        let v = p.state_json(5_000);
        assert_eq!(v["support"], 1, "text 1 with the amounts: {} {} {}", v["gearOffer"], v["gearSetup"], setup_open());
        assert!(v["context"].is_null() && v["gearOffer"] == false, "the one line");
        assert_eq!(p.support_due(5_500), Some(1), "in the item window too, under „✓ Gemerkt“ (item_json)");
        assert!(include_str!("item.html").contains("if (w && w.same && s.support) { sup(); return; }"));
        p.support_do("close", "");
        assert!(p.state_json(6_000)["support"].is_null(), "× for this moment");
        let page = include_str!("page.html");
        assert!(page.contains("data-sup=\"${a}\"") && page.matches("sup1: \"").count() == 3 && page.contains("Ich baue sie ganz allein, oft bis 5 Uhr morgens – kostenlos für dich."));
        let panel = include_str!("../panel.html");
        assert!(panel.contains("data-howgo=\"pay${a}\"") && panel.contains("class=\"supbox\" id=\"hsup\""), "the box in ✨ Funktionen");
        // 2.1.53 (TEST-53): loyd.gg's words, the three amounts and a custom one.
        assert!(panel.contains("p1: \"Hinter loyd.gg steckt kein Team und keine Firma. Nur ich.") && panel.contains("own: \"Eigener Betrag\"") && panel.contains("data-pay=\"0\""));
        support::with(&p.dir.clone(), |s| *s = support::Support::default());
    }

    /// TEST-51b: „Händler-Suche“ looked like a button and did nothing. Every PoE2 tile in ✨ Funktionen opens
    /// or starts its function (FACT) or shows „So geht’s“ with a button (HOW).
    #[test]
    fn every_feature_tile_does_something() {
        let page = include_str!("../panel.html");
        let block = |name: &str| {
            let at = page.find(&format!("const {name} = {{")).unwrap_or_else(|| panic!("{name} missing"));
            let end = page[at..].find("};").unwrap();
            page[at..at + end].to_string()
        };
        let (fact, how) = (block("FACT"), block("HOW"));
        let v: serde_json::Value = serde_json::from_str(include_str!("../../../../src/data/features.json")).unwrap();
        for f in v["features"].as_array().unwrap() {
            let id = f["id"].as_str().unwrap();
            if id == "vendor" {
                continue;
            }
            let key = |b: &str| b.contains(&format!(" {id}:")) || b.contains(&format!("{{ {id}:")) || b.contains(&format!("\n      {id}:"));
            assert!(key(&fact) || key(&how), "the tile „{id}“ does nothing on a click");
        }
        assert!(page.contains("data-howgo=\"copy\""), "the vendor tile copies its text");
    }

    /// TEST-51b: × on the passive points, then on the gem, then the passive points again – without end.
    /// Every kind closed stays closed until the next area.
    #[test]
    fn closed_context_lines_stay_closed_until_the_next_area() {
        let mut p = Poe2::for_test();
        p.apply_event(&parser::Event::Area { id: "G2_town".into(), level: 32 }, 1_000, true);
        p.context_do("close", "reward", "");
        p.context_do("close", "gem", "");
        let v = p.state_json(2_000);
        assert_eq!(p.context_facts(&v, 2_000).closed, vec!["reward".to_string(), "gem".to_string()]);
        p.apply_event(&parser::Event::Area { id: "G2_town".into(), level: 32 }, 60_000, true);
        let v = p.state_json(61_000);
        assert!(p.context_facts(&v, 61_000).closed.is_empty(), "the next area: all of them again");
    }

    /// TEST-29: a switch by hand kept nothing of where you are, and the clock of the
    /// character picked ran on while another one played.
    #[test]
    fn a_switch_by_hand_keeps_the_area_and_the_clock_waits_for_the_log() {
        let mut p = Poe2::for_test();
        let lv = |name: &str, level: u32| parser::Event::LevelUp { name: name.into(), class: "Hexe".into(), level };
        p.apply_event(&lv("Alte", 20), 1_000, true);
        p.run.level = 20;
        p.apply_event(&parser::Event::Area { id: "G1_1".into(), level: 1 }, 2_000, true);
        p.apply_event(&lv("Neue", 2), 3_000, true);
        p.apply_event(&lv("Neue", 3), 4_000, true);
        assert_eq!(p.run.character.as_deref(), Some("Neue"));
        p.apply_event(&parser::Event::Area { id: "G1_town".into(), level: 15 }, 5_000, true);
        // By hand to the old one (as /poe2/char does).
        p.pick_char(Some("Alte"), 5_000);
        assert_eq!(p.run.area_id.as_deref(), Some("G1_town"), "the place stays");
        assert!(p.state_json(5_000)["area"].is_object(), "the area, quest and boss still show");
        let before = p.run.elapsed(5_000);
        // The log goes on (in town, minutes later): the old one's clock waits.
        p.apply_event(&parser::Event::Area { id: "G1_town".into(), level: 15 }, 65_000, true);
        assert_eq!(p.run.elapsed(125_000), before, "no time for a character not seen playing");
        assert_eq!(p.state_json(65_000)["waiting"], true);
        // 2.3.1 (#45): in the next fight area it runs (it stayed paused until the next level up).
        p.apply_event(&parser::Event::Area { id: "G1_3".into(), level: 3 }, 125_000, true);
        assert_eq!(p.state_json(125_000)["waiting"], false);
        // The new one levels: it is the one playing (back by itself), and counts again.
        p.apply_event(&lv("Neue", 4), 130_000, true);
        assert_eq!(p.run.character.as_deref(), Some("Neue"));
        assert_eq!(p.x.others["Alte"].elapsed(130_000), before, "and none of its time stays with the old one");
        assert_eq!(p.state_json(130_000)["waiting"], false);
        // "+ Neuer Charakter" by hand: the place stays too.
        p.switch_to(None);
        assert_eq!(p.run.area_id.as_deref(), Some("G1_3"));
    }

    /// TEST-30: a fresh install while a level-16 character plays: its last level up
    /// lies far back in a big log (chat and area lines since) – found, with class and
    /// level, and its campaign progress up to the furthest area it entered.
    #[test]
    fn an_existing_character_is_found_far_back_in_a_big_log() {
        let dir = std::env::temp_dir().join(format!("loyd-who-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Client.txt");
        let line = |m: &str| format!("2026/12/06 20:00:00 12345 abc [INFO Client 1234] {m}\r\n");
        let mut text = String::new();
        text += &line("Generating level 1 area \"G1_1\" with seed 1");
        text += &line(": Altes (Hexe) hat Stufe 2 erreicht.");
        text += &line(": Freundin hat das Gebiet betreten.");
        text += &line(": Freundin (Söldnerin) hat Stufe 30 erreicht.");
        text += &line(": Lyra (Hexe) hat Stufe 16 erreicht.");
        // 6 MB of chat and area changes since: more than the history read at the start.
        let chat = line("#Jemand: verkaufe Kram, schreibt mir");
        while text.len() < 6 * 1024 * 1024 {
            text += &chat;
        }
        text += &line("Generating level 16 area \"G1_town\" with seed 1");
        text += &line("Generating level 14 area \"G1_15\" with seed 2");
        text += &line("[SCENE] Set Source [Festungsmauern des Herrenhauses]");
        text += &line("Generating level 15 area \"G1_town\" with seed 1");
        // The party member levels too (she entered the area just before).
        text += &line(": Freundin hat das Gebiet betreten.");
        text += &line(": Freundin (Söldnerin) hat Stufe 31 erreicht.");
        std::fs::write(&path, &text).unwrap();
        let t = tail::Tail::at_end(path.clone()).unwrap();
        let pats = Patterns::default_set();
        let history = t.history(HISTORY_BYTES);
        assert_eq!(who_plays(&pats, &t, &history), Found::Char { name: "Lyra".into(), class: "Hexe".into(), level: 16 }, "not the party member");
        // A new character after it (the Riverbank at level 1): the newest name is still
        // found – the replay decides whether the new one or this one plays.
        let fresh = format!("{text}{}", line("Generating level 1 area \"G1_1\" with seed 9"));
        std::fs::write(&path, &fresh).unwrap();
        let t2 = tail::Tail::at_end(path.clone()).unwrap();
        assert!(matches!(who_plays(&pats, &t2, &t2.history(HISTORY_BYTES)), Found::Char { ref name, .. } if name == "Lyra"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The start as at the first start of 2.1.37: the character found in the log is
    /// set, then what was read is replayed (events in file order).
    fn replay(p: &mut Poe2, name: &str, level: u32, events: &[parser::Event]) {
        p.run.character = Some(name.into());
        p.run.level = level;
        p.run.class = Some("Hexe".into());
        for e in events {
            p.apply_event(e, 1_000, false);
        }
        p.adopt_unnamed_ticks();
        p.catch_up_furthest();
    }

    /// TEST-31 (German game, level-16 character): a new character was made the day
    /// before (Riverbank at level 1), no level up since; today the level-16 one logs
    /// in at Clearfell – where the new one never was. It is that one, with its
    /// progress up to the furthest area it entered, never "Neuer Charakter, 0 von 81".
    #[test]
    fn after_the_character_selection_the_first_area_tells_who_plays() {
        let mut p = Poe2::for_test();
        p.route = route::Route::from_json(route::BUILT_IN_ROUTE, &serde_json::from_str(route::BUILT_IN_FIELDS).unwrap()).unwrap();
        let area = |id: &str, level: u32| parser::Event::Area { id: id.into(), level };
        let scene = |n: &str| parser::Event::AreaName(n.into());
        let events = vec![
            parser::Event::CharSelect,
            area("G1_town", 15),
            area("G1_15", 15),
            scene("Herrenhaus von Ogham"),
            parser::Event::CharSelect,
            // The new character: the Riverbank at level 1.
            area("G1_1", 1),
            parser::Event::CharSelect,
            // Today: logged in at Clearfell – not the new one.
            area("G1_2", 2),
            scene("Lichtfall"),
        ];
        replay(&mut p, "Lyra", 16, &events);
        // 2.3.1: asked, she stands first.
        assert!(p.run.character.is_none() && p.x.who.ask && p.who_names()[0].0 == "Lyra");
        p.pick_char(Some("Lyra"), 1_500);
        assert_eq!(p.run.character.as_deref(), Some("Lyra"), "the existing character, not a new one");
        assert_eq!(p.run.level, 16);
        let done = p.state_json(1)["count"]["done"].as_u64().unwrap();
        // 2.1.39: Beira and the King in the Mists are optional now – they stay yours (9 ticked).
        assert!(done > 8, "its progress up to Ogham Manor: {done}");
        // The new character logs in again where it was (the Riverbank): still the new one.
        let mut q = Poe2::for_test();
        q.route = p.route.clone();
        replay(&mut q, "Lyra", 16, &events[..6]);
        q.apply_event(&parser::Event::CharSelect, 2_000, false);
        q.apply_event(&area("G1_1", 1), 2_000, false);
        assert_eq!(q.run.character, None, "the new character");
        // Its first level up names it (as before).
        q.apply_event(&parser::Event::LevelUp { name: "Neu".into(), class: "Mönch".into(), level: 2 }, 3_000, false);
        assert_eq!(q.run.character.as_deref(), Some("Neu"));
    }

    /// TEST-31: who updates from 2.1.36 keeps every tick – those kept without a name
    /// go to the character the log names; a new character that was none gives its
    /// ticks to the one playing (they were never thrown away).
    #[test]
    fn ticks_from_before_are_never_lost() {
        let mut p = Poe2::for_test();
        p.progress.set("", "G1_1-s1", true);
        p.progress.set("", "x1_clearfell-s1", true);
        replay(&mut p, "Lyra", 16, &[]);
        assert!(p.progress.done("Lyra", "G1_1-s1") && p.progress.done("Lyra", "x1_clearfell-s1"));
        assert!(!p.progress.0.contains_key(""));
        // A new character with ticks that turns out to be the old one: the ticks stay.
        p.switch_to(None);
        p.progress.set("", "x1_grelwood-s1", true);
        p.switch_to(Some("Lyra"));
        assert!(p.progress.done("Lyra", "x1_grelwood-s1"), "kept for the one playing");
    }

    /// 2.1.37f: the pages load anew at an area change, at most every 30 minutes.
    #[test]
    fn the_pages_load_anew_at_an_area_change_now_and_then() {
        let mut p = Poe2::for_test();
        let area = |id: &str| parser::Event::Area { id: id.into(), level: 2 };
        p.apply_event(&area("G1_2"), 1_000, true);
        assert_eq!(p.x.reload_seq, 0, "the first area starts the clock");
        p.apply_event(&area("G1_town"), 10 * 60_000, true);
        assert_eq!(p.x.reload_seq, 0, "10 minutes: not yet");
        p.apply_event(&area("G1_2"), 31 * 60_000, true);
        assert_eq!(p.x.reload_seq, 1, "after 30 minutes, at the next area change");
        p.apply_event(&area("G1_town"), 32 * 60_000, true);
        assert_eq!(p.x.reload_seq, 1);
        p.apply_event(&area("G1_3"), 70 * 60_000, false);
        assert_eq!(p.x.reload_seq, 1, "the log read at the start never reloads");
    }

    /// The 45-minute measurement: each resize of a see-through WebView2 window leaves
    /// memory behind – heights change seldom (taller in steps, shorter only clearly).
    #[test]
    fn window_heights_change_seldom() {
        assert_eq!(steady_height(300.0, 280.0), 300.0, "a little shorter: stays");
        assert_eq!(steady_height(300.0, 200.0), 300.0, "100 px shorter: stays");
        assert_eq!(steady_height(300.0, 150.0), 160.0, "clearly too tall: shorter, in a step");
        assert_eq!(steady_height(300.0, 301.0), 320.0, "taller: a step at once");
        assert_eq!(steady_height(320.0, 318.0), 320.0);
        // A content that changes a little every second: no resize at all.
        let mut h = steady_height(0.0, 250.0);
        let mut resizes = 0;
        for want in [250.0, 262.0, 241.0, 255.0, 270.0, 233.0, 249.0, 278.0, 246.0, 251.0] {
            let n = steady_height(h, want);
            if n != h {
                resizes += 1;
            }
            h = n;
        }
        assert!(resizes <= 1, "{resizes} resizes");
    }

    /// TEST-32: a build picked is still there after the app starts again (kept in
    /// poe2-build.json in the app's folder, read at the start).
    #[test]
    fn a_picked_build_stays_after_a_restart() {
        let mut p = Poe2::for_test();
        // A folder of its own: the other tests pick builds too.
        p.dir = std::env::temp_dir().join(format!("loyd-poe2-restart-{}", std::process::id()));
        std::fs::create_dir_all(&p.dir).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        let slug = p.builds.builds[0].slug.clone();
        p.run.character = Some("Lyra".into());
        p.run.class = Some(p.builds.builds[0].cls.clone());
        p.build_do("pick", &slug);
        // As the start reads it (`start`: poe2-build.json, then each pick migrated).
        let mut again: builds::Picks = read_json(&p.dir_path().join(builds::FILE));
        again.values_mut().for_each(builds::Pick::migrate);
        assert_eq!(again.get("Lyra").and_then(|x| x.slug.clone()), Some(slug), "the build after a restart");
        let _ = std::fs::remove_dir_all(&p.dir);
    }

    /// TEST-32: the app started while the player already stands in Clearfell showed only
    /// the knob until the next area. The log read at the start decides; only a game
    /// started (or ended) while the app runs means the login.
    #[test]
    fn the_app_starting_while_in_an_area_shows_the_windows_at_once() {
        // The start: the replay begins "at the login" and the log's last events decide.
        let start = |events: &[parser::Event]| {
            let mut p = Poe2::for_test();
            p.x.in_menu = true;
            for e in events {
                p.apply_event(e, 1_000, false);
            }
            // Then the first look at the game: already running.
            if login_after_game_change(true, true) {
                p.x.in_menu = true;
            }
            p.x.in_menu
        };
        let area = parser::Event::Area { id: "G1_2".into(), level: 2 };
        let open = parser::Event::CharSelect;
        assert!(!start(&[open.clone(), open.clone(), area.clone()]), "in an area: the windows at once");
        assert!(start(&[area.clone(), open.clone()]), "at the login (the game just started): only the knob");
        assert!(start(&[area.clone(), parser::Event::CharSelect]), "at the character selection: only the knob");
        assert!(start(&[]), "nothing in the log yet: only the knob until an area");
        // While the app runs: a game started or ended means the login.
        assert!(login_after_game_change(false, true));
        assert!(login_after_game_change(false, false));
        assert!(login_after_game_change(true, false), "PoE2 off at the start: nothing shows anyway");
        assert!(!login_after_game_change(true, true));
    }

    /// TEST-29: at the character selection only the knob; an area brings all back.
    #[test]
    fn the_character_selection_hides_the_windows_until_an_area() {
        let pats = Patterns::default_set();
        // 2.1.37c: the game starting (its log opens) is at the login too.
        assert_eq!(parser::parse_line(&pats, "2026/12/06 20:00:00 ***** LOG FILE OPENING *****"), Some(parser::Event::CharSelect));
        let line = |m: &str| format!("2026/12/06 20:00:00 12345 abc [INFO Client 1234] {m}");
        assert_eq!(parser::parse_line(&pats, &line("Async connecting to mil.login.pathofexile2.com:21270")), Some(parser::Event::CharSelect));
        assert_eq!(parser::parse_line(&pats, &line("Connecting to instance server at 1.2.3.4:6112")), None, "an area change is no menu");
        assert_eq!(parser::parse_line(&pats, &line("#Jemand: Async connecting to login")), None, "chat never counts");
        let mut p = Poe2::for_test();
        p.apply_event(&parser::Event::LevelUp { name: "Alte".into(), class: "Hexe".into(), level: 5 }, 1_000, true);
        p.apply_event(&parser::Event::Area { id: "G1_town".into(), level: 15 }, 2_000, true);
        assert!(!p.x.in_menu);
        p.apply_event(&parser::Event::CharSelect, 3_000, true);
        assert!(p.x.in_menu);
        assert_eq!(p.state_json(3_000)["inMenu"], true);
        let t = p.run.elapsed(3_000);
        assert_eq!(p.run.elapsed(60_000), t, "no time in the menu");
        p.apply_event(&parser::Event::Area { id: "G1_town".into(), level: 15 }, 90_000, true);
        assert!(!p.x.in_menu, "back in the game");
        // Spieltest o (Loyd's log, 21.12.): the game starting, the login and a logout to the character selection – the
        // hint and the Ctrl look know it (panes::set_world), also from the main loop (game closed, app started at the login).
        assert_eq!(parser::parse_line(&pats, &line("Async connecting to fra.login.pathofexile2.com:21267")), Some(parser::Event::CharSelect));
        let src = include_str!("mod.rs");
        let sel = &src[src.find("            parser::Event::CharSelect => {\n                changed |= !self.x.in_menu;").unwrap()..];
        assert!(sel[..sel.find("            }\n").unwrap()].contains("panes::set_world(false);"));
        // Spieltest q: logging out, like a new area (teleport, hideout), closes what was open – the overlays come back.
        assert!(sel[..sel.find("\n            }\n            parser::Event::Area").unwrap()].contains("if live {\n                    panes::new_area();"));
        assert!(src.contains("                if live {\n                    panes::new_area();\n                }\n                // Spieltest m: Ctrl asks"));
        let area = &src[src.find("                panes::set_calm(is_town_id(id));").unwrap()..];
        assert!(area[..120].contains("panes::set_world(true);"));
        assert!(src.contains(&["panes::set_world({ let s = state.lock(); !s.x.in_menu && s.game_running ", "});"].concat()));
    }

    /// Spieltest p (Loyd: „Overlays liegen über dem Hauptfenster, nur bei ihm“): the main window in front hides the
    /// overlays like Chrome or Discord; PoE2, the overlays, the panel and its ⚙ windows (ours) keep them; between two
    /// windows nothing changes. The preview stays „Live“ for what showed before (`partsLive`).
    #[test]
    fn the_main_window_in_front_hides_the_overlays() {
        assert!(front_is_ok(true, false, false, false, false), "PoE2");
        assert!(front_is_ok(false, false, true, false, false), "an overlay, the panel, a ⚙ window");
        assert!(!front_is_ok(false, false, true, true, false), "the main window: like any other program");
        assert!(front_is_ok(false, false, true, true, true), "the main window on a second screen beside the game");
        assert!(!front_is_ok(false, false, false, false, true), "Chrome, Discord");
        assert!(front_is_ok(false, true, false, false, false), "no window (between two)");
        let src = include_str!("mod.rs");
        // 2.3.1 (seen with real windows): Windows may still name the game as the front one while the main window lies
        // over it – so no early way out for „PoE2 in front“, and the game is never taken for a program that hides ours.
        let f = &src[src.find("fn front_ok(hub: Option<isize>)").unwrap()..];
        let f = &f[..f.find("\n}\n").unwrap()];
        assert!(!f.contains("return") && f.contains("if poe2 || ours || front.0.is_null() { None }") && f.contains("(front_is_ok(poe2, "));
        assert!(src.contains(&["let (ok, hub_front, covered) = front_ok(hub);\n            if !only_front || !running || ", "ok {"].concat()));
        assert!(src.contains(&["tauri::Manager::get_webview_window(&app, crate::loyd::games::START_LABEL).and_then(|w| w.hwnd().ok())", ".map(|h| h.0 as isize);"].concat()));
        assert!(include_str!("page.html").contains("(r.partsLive || r.partsShown || []).includes(PART)"));
    }

    /// 2.3.1 (Loyd: main window minimized, game running, Windows key, back over the taskbar): where the main window lies
    /// decides, not the window Windows calls the front one.
    #[test]
    fn the_main_window_over_the_game_hides_the_overlays_whoever_is_in_front() {
        let game = Some((0, 0, 2560, 1440));
        let hub = Some((400, 200, 1700, 1100));
        assert_eq!(main_window_lies(hub, game, true, None), MainWindow::Over, "over the game");
        assert_eq!(main_window_lies(hub, game, false, None), MainWindow::Away, "behind the game");
        assert_eq!(main_window_lies(None, game, true, None), MainWindow::Away, "minimized or closed");
        assert_eq!(main_window_lies(hub, None, true, None), MainWindow::Away, "the game minimized");
        assert_eq!(main_window_lies(Some((2560, 0, 4480, 1080)), game, true, None), MainWindow::Beside, "second screen");
        assert_eq!(main_window_lies(Some((2552, -8, 4488, 1088)), game, true, None), MainWindow::Beside, "maximized there: 8 px over the edge");
        assert_eq!(main_window_lies(Some((2400, 100, 3600, 900)), game, true, None), MainWindow::Over, "between both screens");
        assert_eq!(main_window_lies(hub, game, true, Some((0, 0, 2560, 1400))), MainWindow::Away, "a browser covers it fully");
        assert_eq!(main_window_lies(hub, game, true, Some((0, 0, 900, 900))), MainWindow::Over, "a small window in front of it");
        let src = include_str!("mod.rs");
        // At once (no 1.2 s wait) and whether „Nur zeigen, wenn PoE2 vorne ist“ is on or off.
        assert!(src.contains(&["Duration::from_millis(1200) && !(covered && ", "running);"].concat()));
    }

    /// 2.3.1: overlays left out for want of room are named, short, in three languages.
    #[test]
    fn left_out_overlays_are_named_over_the_game() {
        for lang in ["de", "en", "fr"] {
            let names: Vec<&str> = ["cheat", "watch", "gear", "race"].iter().map(|p| parts::part_name(p, lang)).collect();
            assert!(names.iter().all(|n| !n.is_empty()));
            let (text, buttons) = dropped_words(&names, lang);
            assert!(text.ends_with(" +2") && text.chars().count() <= 80, "{text}");
            assert!(buttons.iter().all(|b| !b.is_empty()));
        }
        for p in parts::PARTS.iter().filter(|p| **p != parts::KNOB) {
            assert!(!parts::part_name(p, "de").is_empty(), "{p} has no name");
        }
    }

    #[test]
    fn party_members_are_read_from_join_lines() {
        assert_eq!(parser::joined(": Freundin has joined the area."), Some("Freundin"));
        assert_eq!(parser::joined(": Freundin hat das Gebiet verlassen."), Some("Freundin"));
        assert_eq!(parser::joined(": Amie a rejoint la zone."), Some("Amie"));
        assert_eq!(parser::joined("@From Kunde: has joined the area."), None);
        assert_eq!(parser::joined(": two words has joined the area."), None);
    }

    /// TEST-10: the card was cut off below the clock: it takes the height
    /// its content needs.
    #[test]
    fn the_card_is_as_tall_as_its_content() {
        assert_eq!(card_height(760.0), 760.0);
        assert_eq!(card_height(20.0), 200.0);
        assert_eq!(card_height(9000.0), 1600.0);
    }

    /// The item window: reading it keeps it, going elsewhere closes it.
    #[test]
    fn the_item_window_goes_when_the_pointer_goes() {
        let window = (100, 100, 440, 500);
        let item = (1500, 600);
        assert!(!moved_away(item, (1560, 640), window), "a small move: stays");
        assert!(!moved_away(item, (700, 400), window), "towards the window: stays");
        assert!(moved_away(item, (1900, 900), window), "well away: closes");
        assert!(inside_rect((200, 200), window) && !inside_rect((50, 200), window));
    }

    /// Esc or a click never leaves the keyboard with the overlay: the game
    /// would seem to hang.
    /// A run from the old clock counts no act it already began.
    #[test]
    fn an_old_run_is_measured_from_the_next_act() {
        let mut r = run::Run { act: 1, started_at: Some(1), ..Default::default() };
        assert!(migrate_run(&mut r, r#"{"act":1,"startedAt":1}"#));
        assert_eq!(r.measured_from, 2);
        let mut n = run::Run { act: 1, started_at: Some(1), ..Default::default() };
        assert!(!migrate_run(&mut n, r#"{"act":1,"startedAt":1,"activeMs":5}"#));
        assert_eq!(n.measured_from, 0);
    }

    /// Tests keep out of the player's data (TEST-4 c).
    #[test]
    fn tests_write_only_into_a_test_folder() {
        let p = Poe2::for_test();
        let d = p.dir_path().to_string_lossy().to_lowercase();
        assert!(d.contains("loyd-poe2-test-") && !d.contains("gg.loyd.overlay"));
    }

    /// 2.3.3: who plays is known only after the start – the levels he already had are not won in this session, nor are
    /// those of another character; a fresh one's levels count.
    #[test]
    fn a_session_counts_from_the_level_first_known() {
        let mut p = Poe2::for_test();
        (p.run.level, p.run.character) = (0, None);
        p.start_session();
        p.session_baseline();
        (p.run.level, p.run.character) = (16, Some("LoydTwitch".into()));
        p.session_baseline();
        let r = p.recap_json(crate::clock::now_ms()).unwrap();
        assert_eq!((r["levelFrom"].as_u64(), r["levelTo"].as_u64(), r["points"].as_u64()), (Some(16), Some(16), Some(0)));
        assert!(!Poe2::recap_worth(&r), "nothing happened: it does not open by itself");
        p.run.level = 18;
        p.session_baseline();
        assert_eq!(p.recap_json(crate::clock::now_ms()).unwrap()["points"], 2, "two levels won");
        // Another character: counted anew.
        (p.run.level, p.run.character) = (28, Some("Zweite".into()));
        p.session_baseline();
        assert_eq!(p.recap_json(crate::clock::now_ms()).unwrap()["points"], 0);
        // A new one from level 1.
        (p.run.level, p.run.character) = (1, Some("Neu".into()));
        p.session_baseline();
        p.run.level = 5;
        p.session_baseline();
        assert_eq!(p.recap_json(crate::clock::now_ms()).unwrap()["points"], 4);
        // Known from the start: nothing changes.
        (p.run.level, p.run.character) = (12, Some("Ich".into()));
        p.start_session();
        p.run.level = 15;
        p.session_baseline();
        assert_eq!(p.recap_json(crate::clock::now_ms()).unwrap()["points"], 3);
    }

    /// The recap: a session from start to close, kept (the last 20).
    #[test]
    fn a_session_recap_is_kept() {
        let mut p = Poe2::for_test();
        let _ = std::fs::remove_file(p.dir_path().join(RECAPS));
        p.run.level = 12;
        p.run.area_id = Some("G1_15".into());
        p.start_session();
        assert_eq!(p.session.as_ref().unwrap().areas.len(), 1, "TEST-15: the area it starts in counts");
        p.note_session(&parser::Event::Area { id: "G1_2".into(), level: 3 });
        p.note_session(&parser::Event::Area { id: "G1_3".into(), level: 4 });
        p.run.level = 15;
        p.run.deaths = 2;
        let r = p.end_session().expect("two areas: a recap");
        assert_eq!((r["levelFrom"].as_u64(), r["levelTo"].as_u64(), r["areas"].as_u64(), r["deaths"].as_u64()), (Some(12), Some(15), Some(3), Some(2)));
        assert_eq!(r["points"], 3);
        assert!(Poe2::recap_worth(&r), "3 levels: worth showing");
        assert!(!Poe2::recap_worth(&json!({ "minutes": 4, "points": 0, "acts": [], "asc": false })), "a mini session: only on the button");
        assert_eq!(recaps(p.dir_path()).len(), 1);
        assert_eq!(p.last_recap()["levelTo"], 15, "closed: the last one kept");
        assert!(milestone("de", "level", 20).contains("Stufe 20") && milestone("fr", "act", 2).contains("Acte 2"));
    }

    /// 2.1.25: an act done with ★ rewards not ticked: a warning once per
    /// reward; a death in a boss area opens its box; the card's look.
    /// TEST-18: the card's look must survive an update. A settings file as
    /// 2.1.25/2.1.26 wrote it (and one without the new fold key) reads the
    /// same in this version; the windows' places are in the backup.
    #[test]
    fn card_settings_survive_an_update() {
        let mut p = Poe2::for_test();
        // A folder of its own (the other tests read the shared one's settings).
        p.dir = std::env::temp_dir().join(format!("loyd-poe2-update-{}", std::process::id()));
        std::fs::create_dir_all(&p.dir).unwrap();
        let old = r#"{"dpsMeter.language":"de","loyd.poe2.cardMode":"normal","loyd.poe2.card.build":"false","loyd.poe2.card.tips":"true","loyd.poe2.cardOpacity":"70","loyd.poe2.onlyInFront":"false","loyd.poe2.cardFold":"{\"normal:times\":false,\"all:route\":true}"}"#;
        std::fs::write(p.dir_path().join("settings.json"), old).unwrap();
        let c = p.card_json();
        // 2.1.36: "normal" reads as Profi (moved over at the start).
        assert_eq!(c["mode"], "pro");
        assert_eq!(c["off"], json!(["build"]));
        assert_eq!(c["opacity"], 70);
        assert_eq!(c["fold"], json!({ "normal:times": false, "all:route": true }));
        assert_eq!(setting(p.dir_path(), FRONT_KEY).as_deref(), Some("false"));
        // 2.1.26's file had no fold key: nothing lost, the page brings its own.
        std::fs::write(p.dir_path().join("settings.json"), r#"{"loyd.poe2.cardMode":"compact"}"#).unwrap();
        assert_eq!((p.card_json()["mode"].clone(), p.card_json()["fold"].clone()), (json!("simple"), json!({})));
        // Rubbish in the fold key is not taken.
        assert!(fold_ok(r#"{"normal:build":true}"#) && !fold_ok(r#"{"x":"<script>"}"#) && !fold_ok("[1,2]"));
        for f in ["poe2-window.json", "poe2-tree-window.json", "poe2-trade-window.json", "settings.json", "poe2-worn.json"] {
            assert!(crate::loyd::backup::OWN.contains(&f), "{f} in the backup");
        }
        let _ = std::fs::remove_dir_all(p.dir_path());
    }

    /// For looking at the item window by hand: the states it gets
    /// (LOYD_DUMP=<folder> cargo test dump_item_states -- --ignored).
    #[test]
    #[ignore]
    fn dump_item_states() {
        let Ok(out) = std::env::var("LOYD_DUMP") else { return };
        // Loyd's game test of 26.12. (picture 5): the spear against the sceptre and shield; the same spear with nothing kept.
        {
            let mut p = Poe2::for_test();
            p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
            p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
            p.run.character = Some("Speertest".into());
            p.picks.insert("Speertest".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
            let spear = "Gegenstandsklasse: Speere\nSeltenheit: Magisch\nSummender Hartholz-Speer der Aufnahme\n--------\nPhysischer Schaden: 5-9\nBlitzschaden: 1-6 (lightning)\nKritische Trefferchance: 5.00%\nAngriffe pro Sekunde: 1.60\n--------\nGegenstandsstufe: 2\n--------\nGewährt Fertigkeit: Speerwurf\n--------\n{ Präfix-Modifikator \"Summender\" (Level: 10) — Schaden, Elementar, Blitz, Angriff }\nFügt 1 bis 6(4-6) Blitzschaden hinzu\n{ Suffix-Modifikator \"der Aufnahme\" (Level: 8) — Mana }\nErhaltet 3(2-3) Mana pro getötetem Gegner\n";
            p.note_clipboard(spear);
            p.x.item_price = p.price_offer();
            let _ = std::fs::write(std::path::Path::new(&out).join("speer-leer.json"), p.item_json().to_string());
            p.note_clipboard("Gegenstandsklasse: Zepter\nSeltenheit: Selten\nRunen-Weber\nRasselndes Zepter\n--------\nWille: 117\n--------\nErfordert: Stufe 1\n--------\nGegenstandsstufe: 15\n--------\nGewährt Fertigkeit: Stufe 5 Skelettkrieger\n--------\n+45 zu maximalem Mana\n");
            p.wear_item(1, None);
            p.note_clipboard("Gegenstandsklasse: Schilde\nSeltenheit: Magisch\nGesplitterter Turmschild des Salamanders\n--------\nRüstung: 40\n--------\nErfordert: Stufe 6, 19 Str\n--------\nGegenstandsstufe: 9\n--------\n+9% zu Feuerwiderstand\n");
            p.wear_item(1, Some("off"));
            p.note_clipboard(spear);
            p.x.item_price = p.price_offer();
            let _ = std::fs::write(std::path::Path::new(&out).join("speer.json"), p.item_json().to_string());
            p.x.worn.remove("Speertest");
            p.save_worn();
        }
        let mut p = Poe2::for_test();
        let _ = std::fs::remove_file(p.dir_path().join(WORN));
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.run.character = Some("Me".into());
        p.picks.insert("Me".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let worn = "Gegenstandsklasse: Helme
Seltenheit: Selten
Sturmkrone
Seidenkapuze
--------
Energieschild: 40
--------
Erfordert: Stufe 20, 30 Int
--------
Gegenstandsstufe: 25
--------
+30 zu maximalem Energieschild
+15 zu Intelligenz
+20 zu maximalem Leben
+10% zu Kältewiderstand
";
        p.note_clipboard(worn);
        p.wear_item(1, None);
        let new = "Gegenstandsstufe: 30
--------
+52 zu maximalem Energieschild
+15 zu Intelligenz
+26 zu maximalem Leben
+18% zu Feuerwiderstand
Kreaturen verursachen 12% erhöhten Schaden
15% erhöhte Betäubungsschwelle
";
        p.note_clipboard(&format!("Gegenstandsklasse: Helme
Seltenheit: Selten
Geisterhaube
Seidenkapuze
--------
Energieschild: 61
--------
Erfordert: Stufe 28, 40 Int
--------
{new}"));
        p.x.item_price = Some(price::with_names(json!({ "state": "ok", "lo": { "amount": 1, "currency": "exalted" }, "hi": { "amount": 10, "currency": "exalted" }, "typical": { "amount": 2, "currency": "exalted" }, "worth": true, "total": 22, "url": "https://www.pathofexile.com/trade2/search/poe2/Forbidden%20Rites/abc", "league": "Forbidden Rites" }), "de"));
        std::fs::write(format!("{out}/item-better.json"), p.item_json().to_string()).unwrap();
        // 2.1.39 (TEST-38): an uncut skill gem at level 6 – ask, "Benutzen", a neutral price.
        p.run.level = 6;
        p.note_clipboard("Gegenstandsklasse: Ungeschnittene Fertigkeitengemmen
Seltenheit: Währung
Ungeschnittene Fertigkeitengemme (Stufe 2)
--------
Erzeugt eine Fertigkeitengemme oder stuft eine bestehende Gemme auf Stufe 2 hoch.
--------
Rechtsklicke, um eine Fertigkeitengemme zu schneiden.
");
        p.x.item_price = Some(price::with_names(json!({ "state": "rate", "want": "uncut-skill-gem-2", "have": "exalted", "rate": 1.0, "offers": 17, "unsure": false, "floor": true, "url": "https://www.pathofexile.com/trade2/exchange/poe2/Standard/abc", "league": "Standard" }), "de"));
        std::fs::write(format!("{out}/item-uncut.json"), p.item_json().to_string()).unwrap();
        p.note_clipboard("Gegenstandsklasse: Währung
Seltenheit: Währung
Ungeschnittene Unterstützungsgemme (Stufe 1)
--------
Erzeugt eine Unterstützungsgemme.
");
        std::fs::write(format!("{out}/item-uncut-sup.json"), p.item_json().to_string()).unwrap();
        let strh = "Gegenstandsklasse: Helme
Seltenheit: Selten
Eisenwille
Eisenkappe
--------
Rüstung: 60
--------
Erfordert: Stufe 20, 30 Stä
--------
Gegenstandsstufe: 25
--------
+12 zu Stärke
+40 zu Rüstung
+8% zu Blitzwiderstand
";
        p.note_clipboard(strh);
        p.x.item_price = Some(json!({ "state": "wait", "secs": 12, "auto": true }));
        std::fs::write(format!("{out}/item-str.json"), p.item_json().to_string()).unwrap();
        p.x.item_price = Some(price::with_names(json!({ "state": "ok", "lo": { "amount": 1, "currency": "exalted" }, "hi": { "amount": 20, "currency": "exalted" }, "typical": { "amount": 10, "currency": "exalted" }, "worth": true, "total": 27, "url": "https://www.pathofexile.com/trade2/search/poe2/Forbidden%20Rites/abc", "league": "Forbidden Rites" }), "de"));
        p.item_seq += 1;
        std::fs::write(format!("{out}/item-str-worth.json"), p.item_json().to_string()).unwrap();
        p.picks.clear();
        p.note_clipboard(strh);
        std::fs::write(format!("{out}/item-nobuild.json"), p.item_json().to_string()).unwrap();
        let _ = std::fs::remove_file(p.dir_path().join(WORN));
    }

    /// 2.1.26: the item window with the build and the piece worn; a buyer's
    /// whisper on the list; the best find of a session.
    #[test]
    fn item_with_build_and_worn_piece_and_buy_requests() {
        let mut p = Poe2::for_test();
        let _ = std::fs::remove_file(p.dir_path().join(WORN));
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.run.character = Some("Me".into());
        p.picks.insert("Me".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let helmet = "Item Class: Helmets
Rarity: Rare
Storm Crown
Silk Hood
--------
Energy Shield: 40
--------
Requires: Level 20, 30 Int
--------
Item Level: 25
--------
+30 to maximum Energy Shield
+15 to Intelligence
+20 to maximum Life
";
        assert!(p.note_clipboard(helmet));
        let card = p.item.clone().unwrap();
        assert_eq!(card["fit"]["verdict"], "good", "{card}");
        assert_eq!((card["hasBuild"].as_bool(), card["worn"]["has"].as_bool()), (Some(true), Some(false)));
        p.wear_item(1, None);
        assert!(p.item.as_ref().unwrap()["worn"]["same"].as_bool().unwrap(), "the one worn");
        // 2.1.39: the flat energy shield of a helmet is in its value (40 → 70), as in the game.
        let better = helmet.replace("+30 to maximum Energy Shield", "+60 to maximum Energy Shield").replace("Energy Shield: 40", "Energy Shield: 70").replace("Storm Crown", "Doom Crown");
        assert!(p.note_clipboard(&better));
        assert_eq!(p.item.as_ref().unwrap()["worn"]["compare"]["verdict"], "better");
        assert!(std::fs::read_to_string(p.dir_path().join(WORN)).unwrap().contains("Storm Crown"), "kept per character");
        // A buyer.
        p.note_trade(trade::parse("@From Buyer: Hi, I would like to buy your Doom Crown, Silk Hood listed for 2 exalted in Forbidden Rites (stash tab \"S\"; position: left 1, top 2)", 5).unwrap());
        let t = p.trades_json(10);
        assert_eq!(t["list"][0]["invite"], "/invite Buyer");
        p.trade_do("hide", t["list"][0]["id"].as_u64().unwrap());
        assert!(p.trades_json(10)["list"].as_array().unwrap().is_empty());
        let _ = std::fs::remove_file(p.dir_path().join(WORN));
    }

    /// 2.3.1: with the item check off Ctrl+C is not lost: the own gear is kept all the same (a worn piece after an orb, the
    /// gear setup), no item window comes, and a small hint offers to turn it on – with „Nicht mehr zeigen“.
    #[test]
    fn a_copy_with_the_item_check_off_keeps_the_gear_and_says_so() {
        let mut p = Poe2::for_test();
        let _ = std::fs::remove_file(p.dir_path().join(WORN));
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.run.character = Some("Me".into());
        let boots = "Item Class: Boots\nRarity: Magic\nHale Rough Greaves\n--------\nArmour: 20\n--------\nItem Level: 10\n--------\n+15 to maximum Life\n";
        assert!(p.note_copy(boots, true), "on: the window");
        p.wear_item(1, None);
        let seq = p.item_seq;
        p.x.layout.set_on(parts::ITEM, false);
        // The same boots after an orb: kept in their place, no window, the hint.
        let after = "Item Class: Boots\nRarity: Rare\nDread Track\nRough Greaves\n--------\nArmour: 20\n--------\nItem Level: 10\n--------\n+15 to maximum Life\n10% increased Movement Speed\n";
        assert!(!p.note_copy(after, false));
        assert_eq!(p.item_seq, seq, "no item window");
        assert!(std::fs::read_to_string(p.dir_path().join(WORN)).unwrap().contains("Dread Track"), "the worn piece is kept");
        let now = crate::clock::now_ms();
        assert_eq!(p.note_kind_now(now), Some("itemoff"));
        let v = p.callout_json(now);
        assert_eq!((v["kind"].as_str(), v["buttons"].as_array().map(Vec::len)), (Some("itemoff"), Some(2)), "{v}");
        // Something else in the clipboard: nothing at all.
        let mut q = Poe2::for_test();
        assert!(!q.note_copy("just a text", false) && q.note_kind_now(now).is_none());
        // × closes it, the next Ctrl+C brings it again – every time.
        for _ in 0..5 {
            p.item_off_do("close");
            assert!(p.note_kind_now(now).is_none());
            assert!(!p.note_copy(after, false));
            assert_eq!(p.note_kind_now(now), Some("itemoff"));
        }
        // „Einschalten“: on again, and the item copied is shown without another look at the clipboard.
        p.item_off_do("now");
        assert!(p.x.layout.is_on(parts::ITEM) && p.note_kind_now(now).is_none());
        assert_eq!(ITEM_AGAIN.lock().take().as_deref(), Some(after));
        let _ = std::fs::remove_file(p.dir_path().join(WORN));
    }

    /// 2.3.1: overlays left out are said over the game, and „Doch zeigen“ brings them for good.
    #[test]
    fn left_out_overlays_come_back_with_one_press() {
        let mut p = Poe2::for_test();
        p.x.layout.dropped = vec!["cheat".into(), "watch".into()];
        p.x.layout.set_on("cheat", false);
        let now = crate::clock::now_ms();
        assert_eq!(p.note_kind_now(now), None, "not before it can be seen");
        p.x.drop_until = now + DROP_SHOWN_MS;
        assert_eq!(p.note_kind_now(now), Some("dropped"));
        let v = p.callout_json(now);
        assert!(v["text"].as_str().is_some_and(|t| t.contains(": ")) && v["buttons"].as_array().is_some_and(|b| b.len() == 2), "{v}");
        p.x.layout.show_anyway("cheat");
        assert!(p.x.layout.is_on("cheat") && p.x.layout.dropped == ["watch"] && p.x.layout.wanted.contains("cheat"));
        p.x.layout.set_on("cheat", false);
        assert!(!p.x.layout.wanted.contains("cheat"), "off by hand: no longer kept");
        let c = include_str!("../control.html");
        assert!(c.contains("data-showpart=") && c.contains("/poe2/layout?do=show&v="));
        assert!(include_str!("../hub.html").contains("return demoLine() + tidyAsk() + dropLine() +"), "at the top of the main window");
    }

    /// 2.3.1: on or off is said in words and with a tick, and a slip can be undone at once.
    #[test]
    fn the_chips_say_on_or_off_in_words() {
        let c = include_str!("../control.html");
        for (on, off) in [("✓ An", "Aus"), ("✓ On", "Off"), ("✓ Activé", "Désactivé")] {
            assert!(c.contains(&format!("onW: \"{on}\", offW: \"{off}\"")), "{on}");
        }
        assert!(c.contains("aria-pressed=") && c.contains("esc(on[p] ? TD.onW : TD.offW)"));
        assert!(c.contains("setTimeout(() => saidOff(\"\"), 8000)") && c.contains("offN: \"{p} ausgeschaltet\"") && c.contains("data-tip=\"ctUndoOff\""));
    }

    #[test]
    fn act_end_warning_boss_death_and_the_cards_look() {
        let mut p = Poe2::for_test();
        let _ = std::fs::remove_file(p.dir_path().join(TOLD));
        let r = route::Route::from_json(route::BUILT_IN_ROUTE, &p.fields).unwrap();
        p.set_route(r, "built-in");
        p.run.character = Some("Me".into());
        let done = run::ActDone { act: 1, ms: 40 * 60_000, best_before: None, new_best: false, campaign_ms: None, campaign_new_best: false };
        p.act_missed(1, "de", 1_000);
        assert!(!p.x.missed.is_empty(), "act 1 has ★ rewards");
        // 2.1.51c (Meldung 2: „Lebendiger Ritus“ – the +20 life used, the app said „nicht erledigt“): asked.
        assert!(p.notes.iter().any(|(t, k, _, _)| *k == "miss" && t.starts_with("❓ ") && t.contains("in Akt 1 geholt? Dann abhaken.")), "{:?}", p.notes);
        assert!(!p.notes.iter().any(|(t, _, _, _)| t.contains("liegen lassen")));
        let ogham = p.x.missed.iter().find(|m| m["text"].as_str().is_some_and(|t| t.contains("Leben"))).cloned().expect("the +20 life of the Ogham manor");
        let id = ogham["id"].as_str().unwrap().to_string();
        p.missed_do("one", &id);
        assert!(p.progress.done("Me", &id), "✓ Hab ich ticks it");
        let n = p.x.missed.len() + 1;
        p.x.missed.clear();
        p.act_missed(1, "de", 2_000);
        assert!(p.x.missed.is_empty(), "each reward once ({n} told)");
        // A boss area: two deaths, the box knows.
        let boss = p.route.areas.iter().find(|a| a.boss).unwrap().clone();
        p.run.area_id = Some(boss.id.clone());
        p.note_death();
        p.note_death();
        assert_eq!(p.area_json()["bossDeaths"], 2);
        p.run.area_id = Some(p.route.areas.iter().find(|a| !a.boss && a.id != boss.id).unwrap().id.clone());
        p.note_new_area(3_000);
        assert_eq!(p.x.boss_deaths, None, "a new area: counted anew");
        assert_eq!(p.card_json(), json!({ "mode": "simple", "off": [], "opacity": 88, "fold": {} }));
        // The race: no times from loyd.gg, no line; with them, a note.
        p.x.loyd.insert(1, (45 * 60_000, 45 * 60_000));
        p.run.splits.push(run::Split { act: 1, at: 40 * 60_000 });
        p.session = Some(Session::default());
        p.act_hints(&done, "de", 4_000);
        assert!(p.notes.iter().any(|(t, _, _, _)| t.contains("5 Min schneller als Loyd")), "{:?}", p.notes);
        assert_eq!(p.session.as_ref().unwrap().beat_loyd, vec![1]);
    }

    /// TEST-7 B2: a German game in Herrenhaus von Ogham (G1_15). Once the
    /// route has the game's id, the area is found by it in any game
    /// language, and the boss box shows, also while bosses.json still has
    /// the step's old placeholder id (`frueher`).
    #[test]
    fn the_area_by_its_real_id_in_any_language_with_its_boss_box() {
        let mut p = Poe2::for_test();
        let json = r#"{ "version": 3, "acts": [ { "nr": 1, "areas": [
          { "id": "G1_15", "idSicher": true, "name": { "en": "Ogham Manor" }, "level": 15, "frueher": ["x1_ogham_manor"],
            "steps": [ { "id": "G1_15-s1", "type": "move", "text": { "de": "Durchs Herrenhaus" } },
                       { "id": "G1_15-s2", "type": "boss", "aktBoss": true, "frueher": ["x1_ogham_manor-s2"], "text": { "de": "Graf Geonor besiegen" } } ] } ] } ] }"#;
        p.route = route::Route::from_json(json, &p.fields).expect("test route");
        p.bosses = bosses::Bosses::parse(bosses::BUILT_IN, &serde_json::from_str(bosses::BUILT_IN_FIELDS).unwrap(), bosses::SITES[1]).unwrap();
        for name in ["Herrenhaus von Ogham", "Manoir d'Ogham", "Ogham Manor"] {
            p.run.area_id = Some("G1_15".into());
            p.run.area_name = Some(name.into());
            let a = p.area_json();
            assert_eq!(a["known"], true, "{name}");
            assert_eq!(a["routeId"], "G1_15");
            let box_ = a["bossBox"].as_array().expect("boss box");
            assert_eq!(box_.len(), 1, "{name}: {box_:?}");
            assert!(box_[0]["name"].as_str().unwrap().contains("Geonor"));
        }
    }

    /// TEST-7 B4: at the end of act 1 with nothing ticked the bar was empty.
    /// Where you are counts: the area's place in the act, or (not in the
    /// route yet) its level within the act's levels.
    #[test]
    fn the_bar_follows_where_you_are() {
        let mut p = Poe2::for_test();
        let json = r#"{ "version": 3, "acts": [ { "nr": 1, "areas": [
          { "id": "G1_1", "name": { "en": "The Riverbank" }, "level": 1 },
          { "id": "G1_town", "town": true, "name": { "en": "Clearfell Encampment" } },
          { "id": "x1_grelwood", "idSicher": false, "name": { "en": "The Grelwood" }, "level": 4 },
          { "id": "x1_ogham_manor", "idSicher": false, "name": { "en": "Ogham Manor" }, "level": 15 } ] },
          { "nr": 2, "areas": [ { "id": "G2_1", "name": { "en": "Vastiri Outskirts" }, "level": 16 } ] } ] }"#;
        p.route = route::Route::from_json(json, &p.fields).unwrap();
        p.run.act = 1;
        p.run.area_id = Some("G1_15".into());
        p.run.area_name = Some("Herrenhaus von Ogham".into());
        p.run.area_level = 15;
        let (act, share) = p.act_position().expect("by level");
        assert_eq!(act, 1);
        assert!(share >= 0.9 && share < 1.0, "the end of act 1, not done: {share}");
        p.run.area_id = Some("G1_1".into());
        p.run.area_name = None;
        p.run.area_level = 1;
        assert_eq!(p.act_position(), Some((1, 0.25)), "the first of four areas");
        p.run.act = 0;
        p.run.area_id = Some("G9_9".into());
        p.run.area_level = 0;
        assert_eq!(p.act_position(), None, "nothing known");
    }

    /// A kept place off every screen (a monitor gone): back home.
    #[test]
    fn the_card_stays_reachable() {
        let screens = [(0, 0, 2560, 1440)];
        assert_eq!(place_on_screen(Some((900, 300)), &screens), (900, 300), "kept");
        assert_eq!(place_on_screen(Some((3000, 300)), &screens), HOME, "on a monitor no longer there");
        assert_eq!(place_on_screen(None, &screens), HOME);
        assert_eq!(place_on_screen(Some((-1500, 200)), &[(0, 0, 2560, 1440), (-1920, 0, 1920, 1080)]), (-1500, 200), "left monitor");
    }

    #[test]
    fn the_keyboard_goes_back_to_the_game() {
        assert_eq!(focus_after("/poe2/glossaryToggle", false), Some(WindowOp::GameFocus), "search closed (Esc, × or 🔍)");
        assert_eq!(focus_after("/poe2/glossaryToggle", true), Some(WindowOp::Focus), "search opened: it takes the typing");
        assert_eq!(focus_after("/poe2/do/split", false), Some(WindowOp::GameFocus));
        assert_eq!(focus_after("/poe2/check", false), Some(WindowOp::GameFocus));
        assert_eq!(focus_after("/poe2/ui", false), None, "the page reporting its buttons moves nothing");
        assert_eq!(focus_after("/poe2/drag", false), None);
    }

    /// 2.1.36: the card writes a part only when it changed, by what it wrote
    /// last – the browser gives our SVG icons back in its own words, so a
    /// compare with innerHTML rewrote every button 4× a second (a click
    /// between press and release could be lost, and it cost CPU).
    #[test]
    fn the_card_writes_only_what_changed() {
        let page = include_str!("page.html");
        assert!(page.contains("const setHtml = (el, h) => { if (el._h !== h) { el._h = h; el.innerHTML = h; } };"));
        for id in ["steps", "bossBox", "eplan", "areaRow", "deaths", "emap"] {
            assert!(!page.contains(&format!("$(\"{id}\").innerHTML !==")), "{id}");
        }
    }

    /// 2.1.36: "Einfach" and "Profi". Old looks map over (a player keeps what
    /// the card showed), a new install starts with Einfach; folds move to Profi.
    #[test]
    fn card_looks_simple_and_pro() {
        for (old, played, now) in [
            (Some("compact"), true, "simple"), (Some("normal"), true, "pro"), (Some("all"), false, "pro"),
            (Some("simple"), true, "simple"), (Some("pro"), false, "pro"),
            (None, true, "pro"), (None, false, "simple"), (Some("rubbish"), false, "simple"),
        ] {
            assert_eq!(card_mode_from(old, played), now, "{old:?} played {played}");
        }
        let moved: serde_json::Value = serde_json::from_str(&fold_moved(r#"{"normal:build":false,"all:build":true,"all:times":true,"compact:route":true}"#).unwrap()).unwrap();
        assert_eq!(moved, json!({ "pro:build": false, "pro:times": true }), "normal wins, Kompakt's dropped");
        assert_eq!(fold_moved(r#"{"pro:build":true}"#), None, "nothing old: left alone");
        assert!(fold_ok(&fold_moved(r#"{"normal:route":true}"#).unwrap()));
    }

    /// 2.1.36: each step says how it gets ticked (the app on going further:
    /// required ones; you: optional ones), the boss box looks one area ahead,
    /// "✓ automatisch erkannt" shows for a moment after the app ticked.
    #[test]
    fn steps_say_how_they_get_ticked() {
        let mut p = Poe2::for_test();
        let r = route::Route::from_json(route::BUILT_IN_ROUTE, &p.fields).unwrap();
        p.set_route(r, "built-in");
        p.run.character = Some("Lyra".into());
        // Every step: required ones say "auto", optional ones not.
        let mut kinds = (0, 0);
        for a in p.route.areas.clone() {
            p.run.area_id = Some(a.id.clone());
            for s in p.area_json()["steps"].as_array().cloned().unwrap_or_default() {
                let opt = s["optional"].as_bool().unwrap();
                assert_eq!(s["auto"].as_bool(), Some(!opt), "{s}");
                if opt { kinds.1 += 1 } else { kinds.0 += 1 }
            }
        }
        assert!(kinds.0 > 0, "required steps say auto: {kinds:?}");
        let (i, a) = p.route.areas.iter().enumerate().find(|(i, a)| a.steps.iter().any(|s| !s.optional) && *i + 1 < p.route.areas.len()).map(|(i, a)| (i, a.clone())).expect("an area with a required step");
        // An area before a boss area: its boss box comes as the next one's.
        let before = p.route.areas.windows(2).find(|w| !w[0].boss && w[1].boss && w[0].next_area.is_none()).map(|w| w[0].clone());
        if let Some(b) = before.filter(|b| !p.bosses.card_json(&p.route.areas[p.route.areas.iter().position(|x| x.id == b.id).unwrap() + 1].steps.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "de").is_empty()) {
            p.run.area_id = Some(b.id.clone());
            assert!(p.area_json()["nextBoss"]["bosses"].as_array().is_some_and(|l| !l.is_empty()), "{}", b.id);
        }
        // Going on from the area: its required steps ticked, told for a moment.
        p.run.area_id = Some(a.id.clone());
        p.note_area(true);
        let next = p.route.areas[i + 1..].iter().find(|x| x.id != a.id).unwrap().id.clone();
        p.run.area_id = Some(next);
        p.note_area(true);
        let now = crate::clock::now_ms();
        assert!(p.state_json(now)["autoTick"].as_u64().is_some_and(|n| n >= 1));
        assert!(p.state_json(now + 10_000)["autoTick"].is_null(), "only for a moment");
        let who = "Lyra";
        assert!(a.steps.iter().filter(|s| !s.optional).all(|s| p.progress.done(who, &s.id)));
        assert!(a.steps.iter().filter(|s| s.optional).all(|s| !p.progress.done(who, &s.id)), "optional ones stay yours");
    }

    /// 2.1.35: a weapon set whole – main hand and off hand side by side, the
    /// comparison with the same hand, old keys moved, × per hand.
    #[test]
    fn weapon_sets_whole() {
        let item = |c: &str, name: &str, l: u32| format!("Item Class: {c}\nRarity: Rare\n{name}\nY\n--------\nItem Level: 40\n--------\n+{l} to maximum Life\n");
        // Kept the old way (2.1.34): moved to their set's hands.
        let mut worn: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> = Default::default();
        worn.entry("Ich".into()).or_default().insert("wands#1".into(), item("Wands", "Alter Stab", 10));
        worn.entry("Ich".into()).or_default().insert("rings#1".into(), item("Rings", "Ring", 10));
        assert!(migrate_worn(&mut worn));
        assert!(worn["Ich"].contains_key("set1:main") && worn["Ich"].contains_key("rings#1") && !worn["Ich"].contains_key("wands#1"));
        let mut p = Poe2::for_test();
        p.run.character = Some("Ich".into());
        p.x.worn = worn;
        // A shield: set 1 shows its main hand (the wand) and a free off hand.
        assert!(p.note_clipboard(&item("Shields", "Schild", 20)));
        let w = &p.item.as_ref().unwrap()["worn"];
        assert_eq!((w["hand"].as_str(), w["sets"][0]["main"].as_str(), w["sets"][0]["off"].is_null()), (Some("off"), Some("Alter Stab"), true), "{w}");
        p.wear_item(1, None);
        // A two-handed staff in set 2: both hands taken; a bow: the quiver's hand stays.
        assert!(p.note_clipboard(&item("Staves", "Großer Stab", 30)));
        p.wear_item(2, None);
        assert!(p.note_clipboard(&item("Wands", "Neuer Stab", 15)));
        let w = &p.item.as_ref().unwrap()["worn"];
        assert_eq!((w["sets"][0]["off"].as_str(), w["sets"][1]["both"].as_bool()), (Some("Schild"), Some(true)), "{w}");
        assert!(w["compare"].is_object(), "compared with the main hand kept");
        // × on set 1's off hand: free again, the main hand stays.
        p.unwear_hand(1, "off");
        assert!(!p.x.worn["Ich"].contains_key("set1:off") && p.x.worn["Ich"].contains_key("set1:main"));
        p.unwear_hand(1, "nichts");
        assert!(p.x.worn["Ich"].contains_key("set1:main"), "only main/off");
        let bow = |c: &str| items::parse(&item(c, "B", 1)).unwrap().hands();
        assert_eq!(bow("Bows"), items::Hands::Bow);
    }

    /// 2.1.40 (launch): the Drops note on the card (× hides it for the day), the league note
    /// (GGG's words: Varric, supply caches), the start page's stream line and build check –
    /// in three languages.
    #[test]
    fn launch_notes() {
        assert_eq!(local_day(crate::loyd::live::LAUNCH_AT.unwrap()).len(), 10);
        for l in ["de", "en", "fr"] {
            assert!(league_note(l).contains("Conquerors of Wraeclast") && league_note(l).contains("Varric"), "{l}");
        }
        let mut p = Poe2::for_test();
        p.run.character = Some("Ich".into());
        let s = p.state_json(crate::loyd::live::LAUNCH_AT.unwrap() - 1);
        assert_eq!(s["drops"], false, "before the launch: no Drops note");
        let page = include_str!("page.html");
        assert_eq!(page.matches(", drops: \"").count(), 3);
        assert!(page.contains("$(\"dropsl\").hidden = !dr") && page.contains("loyd.poe2.dropsHidden&v="));
        let start = include_str!("../start.html");
        for k in ["streamToday: \"", "streamDay: \"", "buildCheck: \"", "leagueNote: \""] {
            assert_eq!(start.matches(k).count(), 3, "{k}");
        }
        assert!(start.contains("/start/check?t=") && start.contains("/start/leagueseen?t="));
    }

    /// 2.1.40 (PoE2 1.0: acts 5 and 6, no interludes): act 6 is the last – no "Kampagne
    /// geschafft" after act 4; an area the route does not know after act 4 gets the honest
    /// line "Route für Akt 5–6 folgt" (no crash, no empty block).
    #[test]
    fn act_six_is_the_last() {
        let mut p = Poe2::for_test();
        p.route = route::Route::from_json(route::BUILT_IN_ROUTE, &serde_json::from_str(route::BUILT_IN_FIELDS).unwrap()).unwrap();
        assert_eq!(p.route.last_act(), 6, "the route has areas for acts 1–4 only, the campaign has 6");
        assert_eq!(route::Route::default().last_act(), 6);
        p.x.endgame = endgame::Plan::parse(endgame::BUILT_IN).unwrap();
        p.run.character = Some("Ich".into());
        p.run.splits = (1..=4).map(|act| run::Split { act, at: act as i64 * 3_600_000 }).collect();
        assert!(p.endgame_json().is_null(), "after act 4: not the end of the campaign");
        p.run.splits.push(run::Split { act: 5, at: 5 * 3_600_000 });
        p.run.splits.push(run::Split { act: 6, at: 6 * 3_600_000 });
        assert!(!p.endgame_json().is_null(), "after act 6: the campaign is done");
        // An area of act 5 the route does not have yet (2.1.51: the route knows acts 5–6 now – a made-up id).
        p.run.act = 5;
        p.run.area_id = Some("G5_99".into());
        let a = p.area_json();
        assert_eq!((a["known"].as_bool(), a["act"].as_u64()), (Some(false), Some(5)), "{a}");
        let page = include_str!("page.html");
        assert_eq!(page.matches("routeLater: \"").count(), 3, "DE/EN/FR");
        assert!(page.contains("a.act >= 5 && a.act <= 6 && !a.town ? t.routeLater"));
    }

    /// 2.1.39 release (update from 2.1.38): the data folder as 2.1.38 leaves it is read unchanged –
    /// the gear kept per character (two weapon sets), each character's build and its progress, the
    /// run, the settings; nothing is rewritten on load.
    #[test]
    fn data_from_2_1_38_is_kept() {
        let dir = std::env::temp_dir().join(format!("loyd-poe2-238-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let item = |c: &str, n: &str, l: &str| format!("Item Class: {c}\nRarity: Rare\n{n}\nX\n--------\nItem Level: 25\n--------\n{l}\n");
        let worn = serde_json::to_string_pretty(&json!({
            "Furzkopf": { "helmet": item("Helmets", "Sturmkrone", "+30 to maximum Life"), "set1:main": item("Wands", "Alter Stab", "+10 to maximum Life"), "set2:off": item("Foci", "Fokus", "+5 to maximum Mana") },
            "Zweiter": { "ring:left": item("Rings", "Ring", "+9 to Strength") },
        }))
        .unwrap();
        let worn = worn.as_str();
        let picks = r#"{"Furzkopf":{"slug":"minion-army-infernalist","none":false,"builds":{"minion-army-infernalist":{"ticked":["n:1","g:0"],"unticked":["g:3"],"told_sections":[1,2],"told_trials":[1],"trials_done":[1]},"boneshatter-titan":{"ticked":["n:5"],"unticked":[],"told_sections":[1],"told_trials":[],"trials_done":[]}}},"Zweiter":{"slug":null,"none":true,"builds":{}}}"#;
        let settings = r#"{"loyd.poe2.cardMode":"pro","loyd.poe2.onlyInFront":"1"}"#;
        let run = r#"{"character":"Furzkopf","class":"Hexe","level":23,"act":2,"cruel":false,"deaths":4}"#;
        for (f, t) in [(WORN, worn), (builds::FILE, picks), ("settings.json", settings), ("poe2-run.json", run)] {
            std::fs::write(dir.join(f), t).unwrap();
        }
        let x = Extra::load(&dir);
        let want: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> = serde_json::from_str(worn).unwrap();
        assert_eq!(x.worn, want, "gear kept as it was");
        assert_eq!(std::fs::read_to_string(dir.join(WORN)).unwrap(), worn, "not rewritten");
        let mut p: builds::Picks = read_json(&dir.join(builds::FILE));
        p.values_mut().for_each(builds::Pick::migrate);
        let f = &p["Furzkopf"];
        assert_eq!(f.slug.as_deref(), Some("minion-army-infernalist"));
        let pr = &f.builds["minion-army-infernalist"];
        assert!(pr.ticked.contains("n:1") && pr.unticked.contains("g:3") && pr.trials_done.contains(&1), "{pr:?}");
        assert!(f.builds["boneshatter-titan"].ticked.contains("n:5"), "each build its own progress");
        assert!(p["Zweiter"].none, "a character without a build stays so");
        assert_eq!(setting(&dir, CARD_MODE_KEY).as_deref(), Some("pro"));
        assert_eq!(setting(&dir, FRONT_KEY).as_deref(), Some("1"));
        let r = load_run(&dir);
        assert_eq!((r.character.as_deref(), r.level, r.act, r.deaths), (Some("Furzkopf"), 23, 2, 4));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2.1.39 (TEST-37, sceptre "Runen-Weber": "Gewährt Fertigkeit: Stufe 5 Skelettkrieger", "Wille: 117";
    /// the app said only "Teilweise – Stärke eher nicht"): the skill on top and a big plus for the
    /// skeleton build, spirit counted; the German words read.
    #[test]
    fn a_granted_skill_and_spirit_count() {
        let mut p = Poe2::for_test();
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.run.character = Some("Furzkopf".into());
        p.picks.insert("Furzkopf".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let sceptre = "Gegenstandsklasse: Zepter
Seltenheit: Selten
Runen-Weber
Zepter
--------
Wille: 117
--------
Anforderungen:
Stufe: 12
Stärke: 20
Intelligenz: 20
--------
Gegenstandsstufe: 14
--------
Gewährt Fertigkeit: Stufe 5 Skelettkrieger
--------
+22 zu maximalem Mana
+23 zu maximalem Mana
+12 zu Stärke
";
        assert!(p.note_clipboard(sceptre));
        let c = p.item.clone().unwrap();
        assert_eq!((c["grants"]["name"].as_str(), c["grants"]["level"].as_u64(), c["grants"]["forBuild"].as_bool()), (Some("Skelettkrieger"), Some(5), Some(true)), "{c}");
        assert_eq!(c["spirit"].as_f64(), Some(117.0));
        assert_eq!(c["fit"]["verdict"], "good", "{}", c["fit"]);
        assert!(c["fit"]["good"].as_array().unwrap().iter().any(|g| g == "skill") && c["fit"]["good"].as_array().unwrap().iter().any(|g| g == "spirit"));
        assert_eq!(c["skillForBuild"], "Skelettkrieger");
        assert!(c["mods"].as_array().unwrap().iter().any(|m| m["line"] == "+45 zu maximalem Mana"), "one mana line");
        // A warrior: a skeleton skill is no plus.
        assert!(!items::granted_fits("Skelettkrieger", &[], &["armour".into(), "melee".into()]));
        assert!(items::granted_fits("Skeletal Warrior", &[], &["minion".into()]));
    }

    /// 2.1.39 (TEST-38: an uncut gem said "Behalten – Währung brauchst du zum Verbessern und
    /// Handeln"): it says how to use it instead.
    #[test]
    fn an_uncut_gem_is_used_not_kept() {
        let mut p = Poe2::for_test();
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.run.character = Some("Furzkopf".into());
        p.picks.insert("Furzkopf".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let gem = "Gegenstandsklasse: Ungeschnittene Fertigkeitengemmen
Seltenheit: Währung
Ungeschnittene Fertigkeitengemme (Stufe 2)
--------
Erzeugt eine Fertigkeitengemme oder stuft eine bestehende Gemme auf Stufe 2 hoch.
--------
Rechtsklicke, um eine Fertigkeitengemme zu schneiden.
";
        assert!(p.note_clipboard(gem));
        let c = p.item.clone().unwrap();
        assert!(c["cut"].is_object(), "{c}");
        let r = items::recommend(&c, &json!(null));
        assert_eq!((r["v"].as_str(), r["head"].as_str(), r["why"].as_str()), (Some("use"), Some("use"), Some("uncutUse")), "{r}");
        let page = include_str!("item.html");
        assert_eq!(page.matches("uncutUse: \"").count(), 3, "DE/EN/FR");
    }

    /// 2.1.39 (TEST-37, Lichtfall camp: "Gebietsstufe 15" and a level warning beside "Stadt"):
    /// every town of acts 1–6, the interludes and hideouts is a town by its id; the route's towns too;
    /// the page shows neither the level nor the warning there.
    #[test]
    fn towns_have_no_level_warning() {
        for id in ["G1_town", "G2_town", "G3_town", "G4_town", "G5_town", "G6_town", "P1_town", "P2_town", "HideoutFelled", "G4_town_kingsmarch"] {
            assert!(is_town_id(id), "{id}");
        }
        for id in ["G1_1", "G1_15", "G2_10", "x1_grelwood", "MapTownship"] {
            assert!(!is_town_id(id), "{id}");
        }
        let r: serde_json::Value = serde_json::from_str(route::BUILT_IN_ROUTE).unwrap();
        let towns: Vec<&str> = r["acts"].as_array().unwrap().iter().flat_map(|a| a["areas"].as_array().unwrap()).filter(|a| a["town"] == true).filter_map(|a| a["id"].as_str()).collect();
        assert!(towns.len() >= 4 && towns.contains(&"G2_town"), "acts 1–4 have their towns (the caravan by the route, 2.1.51 with the game's id): {towns:?}");
        let page = include_str!("page.html");
        assert!(page.contains("!a.town && !a.hideout && !PART ? xpNote(") && page.contains("a.level && !a.town && !a.hideout ?"));
    }

    /// 2.1.39 (Loyd's stream: no second weapon in set 1): two one-handed weapons per set,
    /// in set 1 and set 2; a two-hander takes both hands, a shield frees a two-hander's
    /// hand; the comparison uses the right hand; 2.1.38's kept gear reads as before.
    #[test]
    fn two_weapons_in_one_set() {
        let item = |c: &str, name: &str, l: u32| format!("Item Class: {c}\nRarity: Rare\n{name}\nY\n--------\nItem Level: 40\n--------\n+{l} to maximum Life\n");
        let mut p = Poe2::for_test();
        p.run.character = Some("Ich".into());
        // 2.1.38's file: a wand in set 1's main hand, a focus in its off hand – unchanged.
        let mut old = std::collections::BTreeMap::new();
        old.insert("set1:main".to_string(), item("Wands", "Alter Stab", 10));
        old.insert("set1:off".to_string(), item("Foci", "Fokus", 10));
        let mut worn: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> = Default::default();
        worn.insert("Ich".into(), old);
        assert!(!migrate_worn(&mut worn), "2.1.38's keys stay as they are");
        p.x.worn = worn;
        assert!(p.note_clipboard(&item("Wands", "Neuer Stab", 20)));
        let w = p.item.as_ref().unwrap()["worn"].clone();
        assert_eq!((w["oneHand"].as_bool(), w["bestHand"].as_str()), (Some(true), Some("main")), "against the main hand, not the focus: {w}");
        // Two one-handed maces in set 1 and in set 2.
        for n in [1u8, 2] {
            assert!(p.note_clipboard(&item("One Hand Maces", &format!("Keule A{n}"), 20)));
            p.wear_item(n, None);
            assert!(p.note_clipboard(&item("One Hand Maces", &format!("Keule B{n}"), 30)));
            p.wear_item(n, Some("off"));
            let m = &p.x.worn["Ich"];
            assert!(m[&format!("set{n}:main")].contains(&format!("Keule A{n}")) && m[&format!("set{n}:off")].contains(&format!("Keule B{n}")), "set {n}: {m:?}");
        }
        // A third mace: compared with both of set 1, the weaker one is the one to swap.
        assert!(p.note_clipboard(&item("One Hand Maces", "Keule C", 25)));
        let w = p.item.as_ref().unwrap()["worn"].clone();
        assert_eq!((w["best"].as_u64(), w["bestHand"].as_str()), (Some(1), Some("main")), "the 20-life mace goes: {w}");
        assert_eq!(w["sets"][0]["off"].as_str(), Some("Keule B1"));
        // A shield never goes to a "main" key, a two-hander takes both hands.
        assert!(p.note_clipboard(&item("Two Hand Maces", "Hammer", 50)));
        p.wear_item(1, Some("off"));
        assert!(p.x.worn["Ich"]["set1:main"].contains("Hammer") && !p.x.worn["Ich"].contains_key("set1:off"), "a two-hander: both hands");
        assert!(p.note_clipboard(&item("Shields", "Schild", 10)));
        p.wear_item(1, None);
        assert!(p.x.worn["Ich"]["set1:off"].contains("Schild") && !p.x.worn["Ich"].contains_key("set1:main"), "a shield frees the two-hander's hands");
        // A bow keeps its quiver.
        let mut m = std::collections::BTreeMap::new();
        wear_into(&mut m, "set2:off", item("Quivers", "Köcher", 5));
        wear_into(&mut m, "set2:main", item("Bows", "Bogen", 5));
        assert!(m.contains_key("set2:off") && m.contains_key("set2:main"));
        wear_into(&mut m, "set2:off", item("Shields", "Schild", 5));
        assert!(!m.contains_key("set2:main"), "no shield with a bow");
    }

    /// 2.1.46 (Loyd live, Skelett-Scharfschütze · Infernalistin, wand + sceptre): every item-check case
    /// of the stream – the hand by the kind of weapon, a worse sceptre, wands for the build, the worn
    /// piece after an orb, a focus where the sceptre belongs, the minions' values first; both ways round.
    #[test]
    fn a_two_hander_takes_both_hands() {
        let mut p = Poe2::for_test();
        p.dir = p.dir.join("eigen-b47");
        let _ = std::fs::create_dir_all(&p.dir);
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.run.character = Some("Loyd".into());
        p.picks.insert("Loyd".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let jammer = "Gegenstandsklasse: Zauberstäbe\nSeltenheit: Selten\nJammer-Bann\nVerkümmerter Zauberstab\n--------\nErfordert: Stufe 1, 11 Int\n--------\nGegenstandsstufe: 14\n--------\nGewährt Fertigkeit: Stufe 5 Chaosblitz\n--------\n25% erhöhter Zauberschaden (rune)\n+1 zur Stufe aller physischen Zauberfertigkeiten\n+11 zu maximalem Mana\n";
        let triumph = "Gegenstandsklasse: Zepter\nSeltenheit: Selten\nTriumph-Zauber\nRasselndes Zepter\n--------\nWille: 125\n--------\nErfordert: Stufe 1\n--------\nGegenstandsstufe: 15\n--------\nGewährt Fertigkeit: Stufe 7 Skelettkrieger\n--------\n25% erhöhter Wille\nVerbündete in Eurer Präsenz verursachen 52% erhöhten Schaden\n+1 zur Stufe aller Kreaturen-Fertigkeiten\n";
        // Loyd's staff: big numbers, but it takes the wand's hand AND the sceptre's.
        let staff = "Gegenstandsklasse: Stäbe\nSeltenheit: Selten\nDämmer-Pfahl\nVoltaischer Stab\n--------\nErfordert: Stufe 16, 37 Int\n--------\nGegenstandsstufe: 20\n--------\nGewährt Fertigkeit: Stufe 8 Blitzschlag\n--------\n80% erhöhter Zauberschaden\n+2 zur Stufe aller Zauberfertigkeiten\n+40 zu maximalem Mana\n+30 zu maximalem Leben\n";
        for (text, hand) in [(jammer, None), (triumph, Some("off"))] {
            assert!(p.note_clipboard(text));
            p.wear_item(1, hand);
        }
        assert!(p.note_clipboard(staff));
        let c = p.item.clone().unwrap();
        let r = items::recommend(&c, &json!(null));
        let lost = &c["worn"]["lostOff"];
        assert_eq!((lost["kind"].as_str(), lost["name"].as_str(), lost["needed"].as_bool(), lost["main"].as_str()), (Some("sceptre"), Some("Triumph-Zauber"), Some(true), Some("Jammer-Bann")), "{}", c["worn"]);
        assert_ne!(r["v"], "wear", "never 'anlegen': {r}");
        assert_eq!((r["why"].as_str(), r["top"].as_str()), (Some("lostSceptre"), Some("bad")), "{r}");
        // Compared with both hands: the sceptre's lines are lost.
        let cmp = c["worn"]["compare"].to_string();
        assert!(cmp.contains("Kreaturen") || cmp.contains("Wille"), "the sceptre counts: {cmp}");
        // Without a minion build: no "needed" – but still both hands compared and the loss said.
        p.picks.insert("Loyd".into(), builds::Pick { slug: Some("arc-stormweaver".into()), ..Default::default() });
        assert!(p.note_clipboard(staff));
        let c = p.item.clone().unwrap();
        assert_eq!((c["worn"]["lostOff"]["kind"].as_str(), c["worn"]["lostOff"]["needed"].as_bool()), (Some("sceptre"), Some(false)), "{}", c["worn"]);
        // A bow keeps its quiver: nothing lost.
        let mut q = Poe2::for_test();
        q.dir = q.dir.join("eigen-b47-bow");
        let _ = std::fs::create_dir_all(&q.dir);
        q.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        q.run.character = Some("Jäger".into());
        let bow = |name: &str, n: u32| format!("Gegenstandsklasse: Bögen\nSeltenheit: Magisch\n{name}\n--------\nErfordert: Stufe 1\n--------\nGegenstandsstufe: 5\n--------\n{n}% erhöhter physischer Schaden\n");
        let quiver = "Gegenstandsklasse: Köcher\nSeltenheit: Magisch\nKöcher der Eile\n--------\nGegenstandsstufe: 5\n--------\n+20 zu maximalem Leben\n";
        assert!(q.note_clipboard(&bow("Kurzbogen", 10)));
        q.wear_item(1, None);
        assert!(q.note_clipboard(quiver));
        q.wear_item(1, Some("off"));
        assert!(q.note_clipboard(&bow("Langbogen", 40)));
        let c = q.item.clone().unwrap();
        assert!(c["worn"]["lostOff"].is_null(), "a bow keeps its quiver: {}", c["worn"]);
    }

    /// 2.1.47 (2.1.45 report: "alle Fenster gehen nicht weg, werden immer mehr"): notes never pile up,
    /// and every window is made once (a label each – a second build of the same label is refused).
    #[test]
    fn no_price_request_without_a_click_or_the_price_key() {
        // 2.1.48 (Loyd): Ctrl+C is the item check – the price is only offered, nothing asked.
        let p = Arc::new(Mutex::new(Poe2::for_test()));
        let sent = || price::checker().lock().policies.values().map(|x| x.ours.len()).sum::<usize>();
        let before = sent();
        let rare = "Item Class: Boots\nRarity: Rare\nDread Trail\nLaced Boots\n--------\nItem Level: 27\n--------\n+28 to maximum Life\n20% increased Movement Speed\n";
        assert!(p.lock().note_clipboard(rare));
        after_copy(&p, price_key_pressed(crate::clock::now_ms()));
        assert_eq!(p.lock().x.item_price, Some(json!({ "state": "ask" })), "the button, no request");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(sent(), before, "no request went out");
        let magic = "Item Class: Rings\nRarity: Magic\nGlowing Ring of Silence\n--------\nItem Level: 12\n--------\n+6 to Accuracy Rating\n";
        assert!(p.lock().note_clipboard(magic));
        after_copy(&p, false);
        assert_eq!(p.lock().x.item_price, Some(json!({ "state": "none", "why": "magic" })), "why there is none, without asking");
        // The price key: its own copy only (3 s), one press – one price.
        let now = crate::clock::now_ms();
        *PRICE_NEXT.lock() = Some(now - 4_000);
        assert!(!price_key_pressed(now), "an old press: a plain item check");
        *PRICE_NEXT.lock() = Some(now - 500);
        assert!(price_key_pressed(now));
        assert!(!price_key_pressed(now), "taken: the next copy is a plain item check again");
        // Asked only from the click (server) and the price key (after_copy) – nowhere else.
        let call = ["start_", "price("].concat();
        let src = include_str!("mod.rs");
        let body = &src[..src.find("mod tests {").unwrap()];
        assert_eq!(body.matches(&format!("{call}state)")).count(), 1, "after_copy only");
        assert_eq!(body.matches(&call).count(), 2, "the definition and after_copy");
        assert_eq!(include_str!("server.rs").matches(&call).count(), 1, "the button's click");
        assert!(include_str!("server.rs").contains("if path == \"/poe2/item/price\" {"));
        // A wait is said, never asked again by itself.
        assert!(!body.contains("price_tries < 2"));
        // 2.1.49: the search's lines are ready with the item; changing them asks nothing.
        assert!(p.lock().note_clipboard(rare));
        after_copy(&p, false);
        let n = p.lock().x.price_filters.len();
        assert!(n >= 2, "life total, movement speed, item level");
        let life_on = p.lock().x.price_filters[0].on;
        p.lock().price_filter(0, "on");
        assert_ne!(p.lock().x.price_filters[0].on, life_on);
        p.lock().price_filter(0, "min+");
        p.lock().price_filter(99, "on");
        assert_eq!(p.lock().x.item_price, Some(json!({ "state": "ask" })));
        assert_eq!(p.lock().item_json()["priceFilters"].as_array().map(Vec::len), Some(n));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(sent(), before, "still no request");
        let page = include_str!("item.html");
        assert!(page.contains("else p.state = \"ask\""), "after the wait: the button again");
    }

    #[test]
    fn notes_never_pile_up_and_windows_are_one_each() {
        let mut p = Poe2::for_test();
        for i in 0..50 {
            p.push_note(format!("Hinweis {i}"), "info", 7_000, 1_000);
        }
        assert!(p.notes.len() <= 1 + NOTES_WAITING, "{}", p.notes.len());
        assert!(p.notes.iter().map(|n| n.3).max().unwrap() <= 1_000 + 7_000 * (1 + NOTES_WAITING as i64), "never far ahead");
        p.push_note("Hinweis 49".into(), "info", 7_000, 1_000);
        assert_eq!(p.notes.iter().filter(|n| n.0 == "Hinweis 49").count(), 1, "the same text not twice");
        p.push_note("live".into(), "live", 6_000, 1_000);
        for i in 0..10 {
            p.push_note(format!("später {i}"), "info", 7_000, 1_000);
        }
        assert!(p.notes.iter().any(|n| n.1 == "live"), "a live note is never pushed out");
        // … and it comes next, right after the one showing.
        let mut q = Poe2::for_test();
        q.push_note("eins".into(), "info", 7_000, 0);
        q.push_note("zwei".into(), "info", 7_000, 0);
        q.push_note("drei".into(), "miss", 7_000, 0);
        q.push_note("Loyd live".into(), "live", 6_000, 1_000);
        assert_eq!(q.note_kind_now(6_000), Some("info"));
        assert_eq!(q.note_kind_now(7_500), Some("live"), "next after the one showing");
        assert_eq!(q.note_kind_now(13_500), Some("info"), "then the others");
        // Every window of the overlay has its own fixed label and is looked up before it is made.
        for src in [include_str!("mod.rs"), include_str!("parts.rs"), include_str!("wins.rs"), include_str!("tour.rs")] {
            for (i, pat) in src.match_indices("WebviewWindowBuilder::new(app, ") {
                if src[i + pat.len()..].starts_with('"') {
                    continue; // this test itself
                }
                let before = &src[i.saturating_sub(2500)..i];
                assert!(before.contains("get_webview_window(") || before.contains("// created once"), "a window made without looking first: {}", &src[i..i + 80]);
            }
        }
    }

    #[test]
    fn notes_close_and_a_reply_comes_when_safe() {
        let mut p = Poe2::for_test();
        p.push_note("live".into(), "live", 6_000, 1_000);
        p.push_note("next".into(), "info", 5_000, 1_000);
        assert_eq!(p.note_kind_now(2_000), Some("live"));
        p.close_note(2_000);
        assert_eq!((p.note_kind_now(2_000), p.note_kind_now(6_900), p.note_kind_now(7_100)), (Some("info"), Some("info"), None), "the next moves up");
        // A report answered: in town, once.
        p.notes.clear();
        p.run.area_id = Some("G2_9_1".into());
        p.x.attn.area(0);
        p.x.report_done = Some(("nr1".into(), "Ist behoben, danke!".into()));
        p.check_attention(60_000);
        assert_eq!(p.note_kind_now(60_000), None, "not in a fight area");
        p.run.area_id = Some("G1_town".into());
        p.check_attention(61_000);
        assert_eq!(p.note_kind_now(61_000), Some("reply"));
        assert!(p.callout_json(61_000)["text"].as_str().is_some_and(|t| t.contains("Ist behoben")));
        p.close_note(61_500);
        p.check_attention(62_000);
        assert_eq!(p.note_kind_now(62_000), None, "once");
        // 2.1.50 (Loyd's test): PoE2 away (in the browser) – the note waits, never spent unseen;
        // back in the game it comes. The overlay hidden (F7, the knob) is not "unseen".
        p.notes.clear();
        p.x.report_done = Some(("nr2".into(), "Test zurück".into()));
        p.x.unseen = true;
        p.check_attention(63_000);
        assert_eq!(p.note_kind_now(63_000), None, "unseen: waits");
        p.x.unseen = false;
        p.x.layout.collapsed = true;
        p.window_hidden = true;
        p.check_attention(64_000);
        assert_eq!(p.note_kind_now(64_000), Some("reply"), "hidden overlay: still comes");
        assert_eq!(p.callout_json(64_000)["text"], "📬 Antwort von Loyd: Test zurück", "no \"behoben\" unless marked done");
        p.notes.clear();
        p.x.report_done = Some(("nr3".into(), "Ist drin".into()));
        p.x.report_fixed = true;
        p.check_attention(65_000);
        assert_eq!(p.callout_json(65_000)["text"], "📬 Antwort von Loyd: Ist drin · Behoben ✅");
        // Live too with the overlay hidden; the live note set to "aus": none.
        p.notes.clear();
        let mut a = attention::Attention::default();
        a.area(0);
        assert!(a.live_due(true, true, "gross", true, 66_000) && !attention::Attention::default().live_due(true, true, "aus", true, 66_000));
        // The window: a one-time note passes a hidden overlay, a tip does not (the loop in start()).
        let src = include_str!("mod.rs");
        assert!(src.contains("let notes = front && ((by_hand || auto) && { let s = state.lock(); s.callouts_on() || s.build_on() } || (by_hand || auto_any) && mine);"));
        assert!(src.contains("let auto_any = crate::loyd::games::visible(crate::loyd::games::POE2) && show;") && src.contains("state.lock().x.unseen = !((by_hand || auto_any) && front);"));
    }

    #[test]
    fn a_minion_build_with_wand_and_sceptre() {
        let mut p = Poe2::for_test();
        p.dir = p.dir.join("eigen-a46");
        let _ = std::fs::create_dir_all(&p.dir);
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.run.character = Some("Loyd".into());
        p.picks.insert("Loyd".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        let wand = |name: &str, base: &str, il: u32, lvl: u32, mods: &str| format!("Gegenstandsklasse: Zauberstäbe\nSeltenheit: Selten\n{name}\n{base}\n--------\nErfordert: Stufe 1, 11 Int\n--------\nGegenstandsstufe: {il}\n--------\nGewährt Fertigkeit: Stufe {lvl} Chaosblitz\n--------\n{mods}");
        let sceptre = |rarity: &str, name: &str, il: u32, spirit: u32, lvl: u32, mods: &str| {
            let head = if rarity == "Selten" { format!("{name}\nRasselndes Zepter") } else { name.to_string() };
            format!("Gegenstandsklasse: Zepter\nSeltenheit: {rarity}\n{head}\n--------\nWille: {spirit}\n--------\nErfordert: Stufe 1\n--------\nGegenstandsstufe: {il}\n--------\nGewährt Fertigkeit: Stufe {lvl} Skelettkrieger\n--------\n{mods}")
        };
        let jammer = wand("Jammer-Bann", "Verkümmerter Zauberstab", 14, 5, "25% erhöhter Zauberschaden (rune)\n+1 zur Stufe aller physischen Zauberfertigkeiten\n+11 zu maximalem Mana\nErhaltet 6 Leben pro getötetem Gegner\n");
        let triumph = sceptre("Selten", "Triumph-Zauber", 15, 125, 7, "25% erhöhter Wille\nVerbündete in Eurer Präsenz verursachen 52% erhöhten Schaden\nVerbündete in Eurer Präsenz haben 10% erhöhte Angriffsgeschwindigkeit\nRegeneriert 5.3 Leben pro Sekunde\n+1 zur Stufe aller Kreaturen-Fertigkeiten\n");
        let ghul = sceptre("Selten", "Ghul-Malmer", 4, 120, 2, "20% erhöhter Wille\nVerbündete in Eurer Präsenz verursachen 33% erhöhten Schaden\nRegeneriert 1.3 Leben pro Sekunde\n+1 zur Stufe aller Kreaturen-Fertigkeiten\n19% erhöhte Manaregenerations-Rate\n");
        let check = |p: &mut Poe2, text: &str| -> (serde_json::Value, serde_json::Value) {
            assert!(p.note_clipboard(text));
            let c = p.item.clone().unwrap();
            let r = items::recommend(&c, &json!(null));
            (c, r)
        };
        let wear = |p: &mut Poe2, text: &str, n: u8, hand: Option<&str>| {
            assert!(p.note_clipboard(text));
            p.wear_item(n, hand);
        };
        wear(&mut p, &jammer, 1, None);
        wear(&mut p, &triumph, 1, Some("off"));
        assert!(p.x.worn["Loyd"]["set1:main"].contains("Jammer-Bann") && p.x.worn["Loyd"]["set1:off"].contains("Triumph-Zauber"));
        // A1: the weaker sceptre against the sceptre in the off hand – never the wand's lines, never "anlegen".
        let (c, r) = check(&mut p, &ghul);
        let w = &c["worn"];
        assert_eq!((w["bestHand"].as_str(), w["compare"]["verdict"].as_str(), w["slot"].as_str()), (Some("off"), Some("worse"), Some("Zepter")), "{w}");
        assert!(!w["compare"].to_string().contains("physischen Zauberfertigkeiten") && !w["compare"].to_string().contains("pro getötetem"), "no wand line: {}", w["compare"]);
        assert_ne!(r["v"], "wear", "{r}");
        // … and the other way round: the better one in the off hand → anlegen.
        wear(&mut p, &ghul, 1, Some("off"));
        let (c, r) = check(&mut p, &triumph);
        assert_eq!((c["worn"]["bestHand"].as_str(), c["worn"]["compare"]["verdict"].as_str(), r["v"].as_str()), (Some("off"), Some("better"), Some("wear")), "{}", c["worn"]);
        wear(&mut p, &triumph, 1, Some("off"));
        // A2: same base, level 1 and skill level 1 against item level 4, skill level 2 – worse, both ways.
        let small = sceptre("Normal", "Rasselndes Zepter", 1, 100, 1, "");
        let four = sceptre("Normal", "Rasselndes Zepter", 4, 100, 2, "");
        wear(&mut p, &four, 1, Some("off"));
        let (c, r) = check(&mut p, &small);
        assert_eq!((c["worn"]["bestHand"].as_str(), c["worn"]["compare"]["verdict"].as_str()), (Some("off"), Some("worse")), "{}", c["worn"]);
        assert_ne!(r["v"], "wear");
        assert!(c["worn"]["compare"]["diffs"].as_array().unwrap().iter().any(|d| d["up"] == false && d["shown"].to_string().contains("Skelettkrieger")), "the skill level goes down: {}", c["worn"]["compare"]);
        wear(&mut p, &small, 1, Some("off"));
        let (c, _) = check(&mut p, &four);
        assert_eq!(c["worn"]["compare"]["verdict"], "better");
        // A plain piece is never taken for the worn one made better (two drops of one base).
        assert!(c["worn"]["upgraded"] != true && !p.x.worn["Loyd"]["set1:off"].contains("Gegenstandsstufe: 4"));
        wear(&mut p, &triumph, 1, Some("off"));
        // A3: wands are the build's too – compared with the worn wand, never "Waffenart nutzt dein Build nicht".
        let plain = wand("Verkümmerter Zauberstab", "Verkümmerter Zauberstab", 1, 1, "");
        let plain = plain.replace("Seltenheit: Selten\nVerkümmerter Zauberstab\nVerkümmerter Zauberstab", "Seltenheit: Normal\nVerkümmerter Zauberstab");
        let thrill = wand("x", "x", 4, 2, "17% erhöhte Manaregenerations-Rate\n").replace("Seltenheit: Selten\nx\nx", "Seltenheit: Magisch\nVerkümmerter Zauberstab der Aufregung");
        wear(&mut p, &plain, 1, None);
        let (c, r) = check(&mut p, &thrill);
        assert_eq!((c["weaponFits"].as_bool(), c["worn"]["bestHand"].as_str(), c["worn"]["compare"]["verdict"].as_str(), r["v"].as_str()), (Some(true), Some("main"), Some("better"), Some("wear")), "{c}");
        wear(&mut p, &thrill, 1, None);
        let (c, r) = check(&mut p, &plain);
        assert_eq!((c["weaponFits"].as_bool(), c["worn"]["compare"]["verdict"].as_str()), (Some(true), Some("worse")));
        assert_ne!(r["why"], "weaponNoFit");
        // A4: the worn sceptre made better with an orb (a new name, one more line) is the worn one – kept anew.
        let magic = sceptre("Magisch", "Rasselndes Zepter der Aufregung", 6, 100, 3, "19% erhöhte Manaregenerations-Rate\n");
        let more = sceptre("Magisch", "Des Beraters Rasselndes Zepter der Aufregung", 6, 100, 3, "Verbündete in Eurer Präsenz verursachen 20% erhöhten Schaden\n19% erhöhte Manaregenerations-Rate\n");
        wear(&mut p, &magic, 1, Some("off"));
        let (c, r) = check(&mut p, &more);
        assert_eq!((c["worn"]["same"].as_bool(), c["worn"]["upgraded"].as_bool(), r["v"].as_str()), (Some(true), Some(true), Some("keepWorn")), "{}", c["worn"]);
        assert!(p.x.worn["Loyd"]["set1:off"].contains("Des Beraters"), "kept anew");
        assert!(p.x.worn["Loyd"]["set1:main"].contains("der Aufregung") && p.x.worn["Loyd"]["set1:main"].contains("Zauberst"), "the wand stays");
        // Another sceptre of that base with other lines is no upgrade.
        let other = sceptre("Magisch", "Rasselndes Zepter des Molches", 6, 100, 3, "+20 zu maximalem Mana\n");
        let (c, _) = check(&mut p, &other);
        assert!(c["worn"]["upgraded"] != true && c["worn"]["same"] == false);
        wear(&mut p, &triumph, 1, Some("off"));
        // A5: a focus where the minion build holds its sceptre – "Nein, dein Build braucht ein Zepter", labelled right.
        let focus = "Gegenstandsklasse: Fokusse\nSeltenheit: Einzigartig\nTodesröcheln\nZweig-Fokus\n--------\nEnergieschild: 30\n--------\nErfordert: Stufe 10, 20 Int\n--------\nGegenstandsstufe: 12\n--------\n+20 zu Intelligenz\n+30 zu maximalem Energieschild\n";
        let (c, r) = check(&mut p, focus);
        assert_eq!((c["offNeeds"].as_str(), r["top"].as_str(), r["why"].as_str(), c["worn"]["slot"].as_str()), (Some("sceptre"), Some("bad"), Some("offSceptre"), Some("Zepter")), "{c}\n{r}");
        // A6: "+1 zur Stufe aller Kreaturen-Fertigkeiten" is the first reason; spell damage hardly counts.
        let four_skel = sceptre("Normal", "Rasselndes Zepter", 8, 100, 4, "");
        let breeder = sceptre("Magisch", "Des Zuchtmeisters Rasselndes Zepter des Molches", 8, 100, 2, "+1 zur Stufe aller Kreaturen-Fertigkeiten\n30% erhöhter Zauberschaden\n");
        wear(&mut p, &four_skel, 1, Some("off"));
        let (c, r) = check(&mut p, &breeder);
        let reason = &c["worn"]["compare"]["reason"];
        assert_eq!((c["worn"]["compare"]["verdict"].as_str(), r["v"].as_str(), reason["up"][0]["name"].as_str()), (Some("better"), Some("wear"), Some("minionLevels")), "{reason}");
        assert!(reason["meh"].as_array().unwrap().iter().any(|m| m == "spell"), "spell damage hardly counts: {reason}");
        assert_eq!(c["fit"]["good"][0], "skill", "{}", c["fit"]);
        // Weapon set 2 only: compared with set 2's sceptre.
        p.x.worn.clear();
        wear(&mut p, &jammer, 2, None);
        wear(&mut p, &triumph, 2, Some("off"));
        let (c, _) = check(&mut p, &ghul);
        assert_eq!((c["worn"]["best"].as_u64(), c["worn"]["bestHand"].as_str(), c["worn"]["compare"]["verdict"].as_str()), (Some(2), Some("off"), Some("worse")), "{}", c["worn"]);
        // Nothing kept: the place is free.
        p.x.worn.clear();
        let (c, _) = check(&mut p, &ghul);
        assert_eq!(c["worn"]["empty"], true);
        // Jewellery with a granted skill: compared with the amulet, no hand.
        let amu = |l: u32| format!("Gegenstandsklasse: Amulette\nSeltenheit: Magisch\nAmulett\n--------\nGegenstandsstufe: 10\n--------\nGewährt Fertigkeit: Stufe {l} Skelettkrieger\n--------\n+1 zur Stufe aller Kreaturen-Fertigkeiten\n");
        wear(&mut p, &amu(3), 1, None);
        let (c, _) = check(&mut p, &amu(1));
        assert_eq!((c["worn"]["twice"].is_null(), c["worn"]["compare"]["verdict"].as_str(), c["worn"]["slot"].as_str()), (true, Some("worse"), Some("Amulette")), "{}", c["worn"]);
        let page = include_str!("item.html");
        for k in ["offSceptre: \"", "wornUp: \"", "minionLevels: \""] {
            assert_eq!(page.matches(k).count(), 3, "{k} DE/EN/FR");
        }
    }

    /// 2.1.46 (Nachtrag: every class, every build): each weapon combination compares the new piece with
    /// the right hand – two-hander, bow + quiver, sword + shield, two daggers, spear, wand + focus, staff;
    /// a roll's range ("15(10-18)") is not a value; every build knows its weapon kinds and values.
    #[test]
    fn every_weapon_combination_compares_the_right_hand() {
        let item = |c: &str, name: &str, l: u32| format!("Item Class: {c}\nRarity: Rare\n{name}\nY\n--------\nItem Level: 40\n--------\n+{l}(10-60) to maximum Life\n");
        let hand = |p: &mut Poe2, text: &str| {
            assert!(p.note_clipboard(text));
            let w = p.item.as_ref().unwrap()["worn"].clone();
            (w["bestHand"].as_str().map(str::to_string), w["compare"]["verdict"].as_str().map(str::to_string), w["slot"].as_str().map(str::to_string))
        };
        let s = |x: &str| Some(x.to_string());
        let combos: [(&str, &str, &str, &str); 7] = [
            ("Two Hand Swords", "", "Two Hand Swords", "main"),
            ("Bows", "Quivers", "Quivers", "off"),
            ("One Hand Swords", "Shields", "Shields", "off"),
            ("One Hand Swords", "Shields", "One Hand Swords", "main"),
            ("Spears", "Shields", "Spears", "main"),
            ("Wands", "Foci", "Foci", "off"),
            ("Staves", "", "Staves", "main"),
        ];
        for (main, off, new, want) in combos {
            let mut p = Poe2::for_test();
            p.dir = p.dir.join("eigen-w46-1");
            let _ = std::fs::create_dir_all(&p.dir);
            p.run.character = Some("Ich".into());
            assert!(p.note_clipboard(&item(main, "Haupt", 30)));
            p.wear_item(1, None);
            if !off.is_empty() {
                assert!(p.note_clipboard(&item(off, "Neben", 30)));
                p.wear_item(1, None);
            }
            let (h, v, slot) = hand(&mut p, &item(new, "Neu", 3));
            assert_eq!((h, v, slot), (s(want), s("worse"), s(new)), "{main} + {off}: {new}");
        }
        // Two daggers: both of the same kind – the weaker one is the one to swap.
        let mut p = Poe2::for_test();
            p.dir = p.dir.join("eigen-w46-2");
            let _ = std::fs::create_dir_all(&p.dir);
        p.run.character = Some("Ich".into());
        assert!(p.note_clipboard(&item("Daggers", "Dolch A", 40)));
        p.wear_item(1, None);
        assert!(p.note_clipboard(&item("Daggers", "Dolch B", 20)));
        p.wear_item(1, Some("off"));
        assert_eq!(hand(&mut p, &item("Daggers", "Dolch C", 30)).0, s("off"), "the 20-life dagger goes");
        // The range the game copies is not a value: 15 against 6, not 12.5 against 5.
        assert_eq!(items::strip_ranges("Erhaltet 15(10-18) Leben pro getötetem Gegner"), "Erhaltet 15 Leben pro getötetem Gegner");
        assert_eq!(items::strip_ranges("20(20-26)% erhöhter Wille (augmented)"), "20% erhöhter Wille (augmented)");
        assert_eq!(items::norm("+11(10-14) zu maximalem Mana"), items::norm("+11 zu maximalem Mana"));
        // Every build – loyd.gg's and the previews (Duellant, Schatten …) – knows its weapon kinds and values.
        let b = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        assert!(b.builds.len() >= 27, "{}", b.builds.len());
        for x in &b.builds {
            let kinds: Vec<&str> = x.values.weapons.iter().filter_map(|w| items::weapon_kind_of(w)).collect();
            assert!(!kinds.is_empty(), "{}: main-hand kinds", x.slug);
            assert!(!x.values.want.is_empty() && !x.values.not.is_empty(), "{}: values", x.slug);
        }
        let get = |s: &str| b.builds.iter().find(|x| x.slug == s).unwrap();
        assert!(get("minion-army-infernalist").values.weapons.iter().any(|w| items::weapon_kind_of(w) == Some("wand")));
        assert!(!get("cyclone-master-at-arms").values.weapons.is_empty());
        assert!(get("shield-wall-smith-of-kitava").values.weapons.iter().any(|w| w == "shields"), "{:?}", get("shield-wall-smith-of-kitava").values.weapons);
        assert!(!get("plants-lich").values.want.iter().any(|w| w == "minion"), "a spell lich is no minion build");
    }

    /// 2.1.46 (Loyd live, Lichtfall-Lager: only the done "mit Renly, Una und Finn sprechen"): nothing left in
    /// the camp – the box says where the story goes on (the Grelwood's task); the 1.0 quests are there, optional;
    /// Balbala is needed for the Ascendancy, not optional.
    #[test]
    fn the_story_goes_on_from_the_camp() {
        let mut p = Poe2::for_test();
        p.route = route::Route::from_json(route::BUILT_IN_ROUTE, &serde_json::from_str(route::BUILT_IN_FIELDS).unwrap()).unwrap();
        p.run.character = Some("Loyd".into());
        p.run.area_id = Some("G1_town".into());
        let town = p.route.area("G1_town").unwrap().clone();
        // 2.1.51: the league's quest is loyd.gg's own step now (in Clearfell), ours gone – its tick carried over.
        assert!(!town.steps.iter().any(|s| s.id == "z10_varric_1"));
        assert!(p.route.areas.iter().flat_map(|a| a.steps.iter()).any(|s| s.id == "x1_clearfell-s2" && s.earlier.iter().any(|e| e == "z10_varric_1")), "the league's quest");
        let a = p.area_json();
        assert!(a["upNext"].is_null() || town.steps.iter().all(|s| s.optional), "something to do here: no 'weiter'");
        for s in &town.steps {
            p.progress.set("Loyd", &s.id, true);
        }
        let a = p.area_json();
        let up = &a["upNext"];
        assert!(up["area"].is_string() && up["task"].is_string(), "{a}");
        let balbala = p.route.area("x2_traitors_passage").unwrap();
        assert!(balbala.steps.iter().any(|s| s.boss && s.asc && !s.optional), "Balbala: needed for the Ascendancy");
        let page = include_str!("page.html");
        assert!(page.contains("a.upNext && a.upNext.area") && page.matches("bossAsc: \"").count() == 3);
    }

    /// 2.1.34 (TEST-24): windows from the card open beside it without a gap, on
    /// the side with more room, on the screen; passing over the game keeps
    /// them (only card and item window give the keyboard back on leaving).
    #[test]
    fn windows_open_beside_the_card_and_stay() {
        let screen = (0, 0, 2560, 1440);
        // Card on the left: the window on its right, touching it.
        assert_eq!(beside((46, 166, 302, 200), (560, 480), screen), (348, 166));
        // Card on the right: on its left, touching it.
        assert_eq!(beside((2200, 300, 302, 200), (560, 480), screen), (1640, 300));
        // Low on the screen: pushed up to fit.
        assert_eq!(beside((46, 1300, 302, 200), (560, 480), screen).1, 960);
        // Second screen to the left (negative x).
        assert_eq!(beside((-1800, 100, 302, 200), (1000, 700), (-1920, 0, 1920, 1080)), (-1498, 100));
        // Passing over the game: the overview, the panel keep the keyboard;
        // the card and the item window give it back (2.1.33 stays).
        for l in [PANEL_LABEL, FEATURES_LABEL] {
            assert!(!gives_back_on_leave(l), "{l}");
        }
        assert!(gives_back_on_leave(WINDOW_LABEL) && gives_back_on_leave(ITEM_LABEL));
        // A real click into the game closes it; the mouse only passing does not.
        assert!(closes_on_game_click(true, true));
        assert!(!closes_on_game_click(true, false), "still in front: stays");
        assert!(!closes_on_game_click(false, true), "the card had it: nothing to close");
        assert!(give_back(true, false, false), "the card, the mouse gone: back to the game");
        assert!(!give_back(true, true, false), "many clicks on the card: stays (2.1.33)");
    }

    /// 2.4.0: „Was kann die App?“ open over the game: the overlays go as for the main window (never over its buttons).
    #[test]
    fn the_large_window_hides_the_overlays_too() {
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let big = src.find(&["get_webview_window(&app, FEATURES_LABEL).filter(|w| ", "w.is_visible()"].concat()).expect("the large window is asked");
        let hub = src.find(&["let hub = big", ".or(hub);"].concat()).expect("it counts as the main window");
        let asked = src.find(&["let (ok, hub_front, covered) = ", "front_ok(hub);"].concat()).unwrap();
        assert!(big < hub && hub < asked);
        // Over the game and in front: the overlays go; closed: the main window decides as before.
        assert_eq!(main_window_lies(Some((300, 200, 1300, 920)), Some((0, 0, 2560, 1440)), true, None), MainWindow::Over);
    }

    /// 2.1.34: what runs while the server holds the module's state (opening a
    /// window from the card) never takes it again – that hung the card.
    #[test]
    fn opening_a_window_never_takes_the_state_again() {
        // Line ends as checked out (CRLF on a Windows runner): one kind.
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        for f in ["fn place_beside_card(", "fn features_window(", "fn panel(app"] {
            let at = src.find(f).unwrap_or_else(|| panic!("{f}"));
            let body = &src[at..at + src[at..].find("\n}\n").unwrap()];
            assert!(!body.contains("STATE.get()") && !body.contains("state.lock()"), "{f} takes the state");
        }
    }

    /// 2.1.34 (TEST-24, step 8): Settings → Über shows the file the route reads:
    /// none before one is found, then exactly that one (also a picked one).
    #[test]
    fn settings_show_the_log_the_route_reads() {
        let mut p = Poe2::for_test();
        assert_eq!(log_in_use(&p), None, "nothing read yet: \"nicht gefunden\"");
        let dir = std::env::temp_dir().join(format!("loyd-log-shown-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("Client.txt");
        std::fs::write(&file, "2026/12/05 10:00:00 1 a [INFO Client 1] Generating level 1 area \"G1_1\" with seed 1\n").unwrap();
        // The same field the follower reads the route's lines from.
        let t = tail::Tail::at_end(file.clone()).unwrap();
        p.log_path = Some(t.path.clone());
        assert_eq!(log_in_use(&p).as_deref(), Some(file.display().to_string().as_str()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2.1.33 (TEST-24): with the mouse on the card, any number of clicks in a
    /// row, a drag right after a click, folding again and again, −/+ several
    /// times: the card keeps taking the mouse and keeps the keyboard; it goes
    /// back to the game once the mouse leaves, never while the search waits.
    #[test]
    fn many_clicks_in_a_row_stay_with_the_card() {
        // The mouse comes onto the card: it takes clicks.
        let (mut taking, mut since) = (false, 0u64);
        let mut tick = |over: bool, ms: u64, taking: &mut bool, since: &mut u64| -> Option<bool> {
            *since += ms;
            let r = ignore_update(over, *taking, *since);
            if r.is_some() {
                *taking = over;
                *since = 0;
            }
            r
        };
        assert_eq!(tick(true, 60, &mut taking, &mut since), Some(false), "onto the card: take clicks");
        // Clicks, a drag, folds, −/+ (each a GameFocus that now changes nothing):
        // the card never starts letting clicks through while the mouse is on it.
        for i in 0..40 {
            let r = tick(true, 60, &mut taking, &mut since);
            assert_ne!(r, Some(true), "click {i}: still taking clicks");
            assert!(give_back(true, true, false) == false, "click {i}: the keyboard stays");
        }
        // Even if something made it let clicks through, within a second it takes them again.
        let mut seen_reassert = false;
        for _ in 0..20 {
            seen_reassert |= tick(true, 60, &mut taking, &mut since) == Some(false);
        }
        assert!(seen_reassert, "taken again at least once a second");
        // The mouse leaves: clicks pass to the game again, the keyboard goes back.
        assert_eq!(tick(false, 60, &mut taking, &mut since), Some(true));
        assert!(give_back(true, false, false));
        // Clicked into the game (it is in front): nothing to do; search open: keep typing.
        assert!(!give_back(false, false, false));
        assert!(!give_back(true, false, true));
        // On the item window or a panel (ours, mouse on it): stays too.
        assert!(!give_back(true, true, false));
        // A click no longer makes the card let clicks through at once.
        assert_eq!(focus_after("/poe2/scale", false), Some(WindowOp::GameFocus));
        assert_eq!(focus_after("/poe2/drag", false), None, "a drag keeps it");
    }

    /// 2.1.52 (TikTok: „muss ich jedes neue Item von Hand eintragen?“): under „✓ Anlegen – besser als dein jetziges
    /// Teil“ the big „🎒 Angelegt? Als mein Teil merken“; a ring asked the hand (until 2.3.2); one
    /// click replaces it there and the window compares with it from then on.
    #[test]
    fn put_on_and_kept_as_my_piece_with_one_click() {
        let mut p = Poe2::for_test();
        p.run.character = Some("Ich".into());
        let ring = |life: u32| format!("Item Class: Rings\nRarity: Rare\nX{life}\nIron Ring\n--------\nItem Level: 50\n--------\n+{life} to maximum Life\n+{}% to Fire Resistance\n+{}% to Cold Resistance\n", life / 2, life / 2);
        assert!(p.note_clipboard(&ring(20)));
        p.wear_item(1, None);
        assert!(p.note_clipboard(&ring(30)));
        p.wear_item(2, None);
        // A better ring: „✓ Anlegen“, the weaker place (left, +20) preselected.
        assert!(p.note_clipboard(&ring(60)));
        let w = p.item.as_ref().unwrap()["worn"].clone();
        assert_eq!((w["compare"]["verdict"].as_str(), w["best"].as_u64(), w["twice"].as_str()), (Some("better"), Some(1), Some("ring")), "{w}");
        // The click (as the button calls /poe2/item/wear?n=1): kept there, the window knows it as worn.
        p.wear_item(1, None);
        let w = &p.item.as_ref().unwrap()["worn"];
        assert_eq!((w["same"].as_bool(), w["sameAt"].as_u64()), (Some(true), Some(1)));
        // From now on compared with it: a +40 ring is better than the right one (+30) only.
        assert!(p.note_clipboard(&ring(40)));
        assert_eq!(p.item.as_ref().unwrap()["worn"]["best"], 2);
        // One place (boots): the single button.
        let page = include_str!("item.html");
        assert!(page.contains("box.hidden = !(it.wearable && !it.example && !it.flask && w && c && !w.same && c.verdict === \"better\");"));
        assert!(page.contains("await call(`/poe2/item/wear?n=${n}${hand ? `&hand=${hand}` : \"\"}`);"));
        assert!(page.contains("row.append(btn(n === (w.best || 1) ? \"sug\" : \"alt\""), "the weaker place preselected");
        for k in ["keepNew: \"", "keptRing: [", "ringOther: [", "ringUnknown: [", "keepNewSet: \"", "keptNew: \""] {
            assert_eq!(page.matches(k).count(), 3, "{k} DE/EN/FR");
        }
        assert!(page.contains("keptNew: \"✓ Gemerkt – ab jetzt vergleiche ich damit\""));
        // 2.1.52b (TEST-52): under „✗ Nicht anlegen“ „Passt zu …, aber dein Teil ist besser“ once – the plain line.
        assert!(page.contains("if (wcmp && wcmp.verdict === \"worse\" && [\"keepSpareAsk\", \"keepSpareWhy\", \"tradeWhyWorn\"].includes(r.why)) {"));
        for k in ["keepSpareAsk", "keepSpareWhy", "tradeWhyWorn"] {
            for l in page.match_indices(&format!("{k}: \"")).map(|(i, _)| &page[i..i + 120.min(page.len() - i)]) {
                assert!(l.contains(", aber dein Teil ist besser") || l.contains(", but yours is better") || l.contains(", mais la tienne est meilleure"), "{l}");
            }
        }
        let _ = std::fs::remove_file(p.dir_path().join(WORN));
    }

    /// 2.1.53 (reports 14.12.: „als Hunter … ein Schild in der Off Hand sei besser“ with a bow build; „er scheint nur
    /// den rechten Ring zu vergleichen“): the off hand follows the main hand (a bow: only a quiver; a two-hander:
    /// none; a quiver only with a bow) – the kept main hand, else the build's weapon; two rings both compared, the
    /// headline names the one to replace or says „schlechter als beide“; a build of another class is said.
    #[test]
    fn the_off_hand_follows_the_weapon_and_both_rings_count() {
        let mut p = Poe2::for_test();
        p.dir = p.dir.join("eigen-nebenhand");
        let _ = std::fs::create_dir_all(&p.dir);
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.run.character = Some("Jagd".into());
        p.run.level = 26;
        let shield = "Item Class: Shields\nRarity: Rare\nX\nTower Shield\n--------\nArmour: 80\n--------\nItem Level: 30\n--------\n+40 to maximum Life\n+20% to Fire Resistance\n";
        let quiver = "Item Class: Quivers\nRarity: Rare\nY\nBroadhead Quiver\n--------\nItem Level: 30\n--------\n+30 to maximum Life\n";
        let off = |p: &Poe2| p.item.as_ref().unwrap()["offNeeds"].as_str().map(str::to_string);
        // 1. A bow build, nothing kept: a shield is no off hand for it.
        p.picks.insert("Jagd".into(), builds::Pick { slug: Some("lightning-arrow-deadeye".into()), ..Default::default() });
        assert!(p.note_clipboard(shield));
        assert_eq!(off(&p).as_deref(), Some("bow"));
        let c = p.item.clone().unwrap();
        let r = items::recommend(&c, &json!(null));
        assert!(c["worn"]["compare"].is_null() && r["why"] == "offBow" && r["v"] != "wear", "{r}");
        assert!(p.note_clipboard(quiver));
        assert_eq!(off(&p), None, "a quiver for the bow");
        // 2. The weapon kept decides: a spear in the main hand – a shield is fine (the Huntress's way).
        let spear = "Item Class: Spears\nRarity: Rare\nZ\nHunting Spear\n--------\nPhysical Damage: 10-20\nAttacks per Second: 1.50\n--------\nItem Level: 30\n";
        assert!(p.note_clipboard(spear));
        p.wear_item(1, None);
        assert!(p.note_clipboard(shield));
        assert_eq!(off(&p), None, "spear and shield");
        assert!(p.note_clipboard(quiver));
        assert_eq!(off(&p).as_deref(), Some("noBow"), "a quiver only with a bow");
        // 3. A quarterstaff: no off hand at all.
        let staff = "Item Class: Quarterstaves\nRarity: Rare\nW\nLong Quarterstaff\n--------\nPhysical Damage: 20-40\nAttacks per Second: 1.40\n--------\nItem Level: 30\n";
        assert!(p.note_clipboard(staff));
        p.wear_item(1, None);
        assert!(p.note_clipboard(shield));
        assert_eq!(off(&p).as_deref(), Some("two"));
        assert_eq!(items::off_hand_blocked(Some(items::Hands::One), &items::parse(shield).unwrap()), None);
        assert_eq!(items::hands_of_kind("two-hand-maces"), items::Hands::Two);
        // 4. The texts (DE/EN/FR).
        let page = include_str!("item.html");
        for k in ["offBow: \"", "offTwo: \"", "offNoBow: \"", "topBetterRing: \"", "topWorseRings: \"", "topSameRing: \""] {
            assert_eq!(page.matches(k).count(), 3, "{k}");
        }
        assert!(page.contains("const both = w.twice === \"ring\" && (w.places || []).filter(Boolean).length === 2;"));
        // 5. Two rings: the weaker one is the one to replace; worse than both is said.
        let ring = |life: u32| format!("Item Class: Rings\nRarity: Rare\nR{life}\nIron Ring\n--------\nItem Level: 50\n--------\n+{life} to maximum Life\n+{}% to Fire Resistance\n+{}% to Cold Resistance\n", life / 2, life / 2);
        assert!(p.note_clipboard(&ring(60)));
        p.wear_item(1, None);
        assert!(p.note_clipboard(&ring(20)));
        p.wear_item(2, None);
        assert!(p.note_clipboard(&ring(40)));
        let w = p.item.as_ref().unwrap()["worn"].clone();
        assert_eq!((w["compare"]["verdict"].as_str(), w["best"].as_u64()), (Some("better"), Some(2)), "better than the right one (+20): {w}");
        assert!(p.note_clipboard(&ring(8)));
        let w = p.item.as_ref().unwrap()["worn"].clone();
        assert_eq!(w["compare"]["verdict"], "worse", "worse than the weaker – so worse than both: {w}");
        // 6. A build of another class: said once and on the card; the report has class and weapon.
        p.run.class = Some("Jägerin".into());
        p.notes.clear();
        p.build_do("pick", "lightning-arrow-deadeye");
        assert!(p.notes.iter().any(|n| n.0.starts_with("⚠️ Dieser Build ist für Waldläufer")), "{:?}", p.notes);
        assert!(p.build_json("de")["otherClass"]["mine"] == "Jägerin");
        let info = p.report_info("2.1.53");
        assert_eq!((info["klasse"].as_str(), info["waffe"].as_str()), (Some("Jägerin"), Some("quarterstaff")));
    }

    /// 2.3.2 (report #49 „Waffen werden nicht angenommen so wie Ringe … nicht angezeigt, ob etwas besser ist“): every way a
    /// ring can go – no question is answered here at all, and nothing is lost.
    #[test]
    fn report_49_rings_are_taken_like_weapons() {
        let now = crate::clock::now_ms();
        let ring = |n: &str, life: u32| format!("Gegenstandsklasse: Ringe\nSeltenheit: Selten\n{n}\nEisenring\n--------\nGegenstandsstufe: 30\n--------\n+{life} zu maximalem Leben\n");
        let fresh = |n: &str| {
            let mut p = Poe2::for_test();
            p.dir = p.dir.join(format!("eigen-ringe-{n}"));
            let _ = std::fs::create_dir_all(&p.dir);
            p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
            p.run.character = Some("Me".into());
            p
        };
        let hands = |p: &Poe2| {
            let n = |k: &str| p.x.worn.get("Me").and_then(|m| m.get(k)).and_then(|t| items::parse(t)).map(|i| i.name);
            (n("ringe#1"), n("ringe#2"))
        };
        let two = |a: &str, b: &str| (Some(a.to_string()), Some(b.to_string()));
        let (a, b, c) = (ring("Eins", 20), ring("Zwei", 30), ring("Drei", 40));
        // The setup: first left, second right, no question.
        let mut p = fresh("a");
        p.gear_setup_do("start", now);
        p.note_clipboard(&a);
        assert_eq!(hands(&p), (Some("Eins".into()), None));
        // Ctrl+C pressed twice on one ring: not on both hands (2.3.1 did that), but asked.
        p.note_clipboard(&a);
        let g = p.state_json(now)["gearSetup"].clone();
        assert_eq!((hands(&p), g["twin"].as_str()), ((Some("Eins".into()), None), Some("ring1")), "{g}");
        // Not answered: the next ring goes right all the same.
        p.note_clipboard(&b);
        assert_eq!(hands(&p), two("Eins", "Zwei"));
        assert!(p.state_json(now)["gearSetup"]["twin"].is_null());
        // A third one: kept at once in the hand kept longer, and „Doch …?“ puts it right without losing one.
        p.note_clipboard(&c);
        assert_eq!(hands(&p), two("Drei", "Zwei"));
        assert!(p.state_json(now)["gearSetup"]["ask"].is_null());
        p.gear_setup_do("other", now);
        assert_eq!(hands(&p), two("Eins", "Drei"), "the first one is back");
        p.gear_setup_do("other", now);
        assert_eq!(hands(&p), two("Drei", "Zwei"), "and back again");
        // Really two the same: one click.
        let mut p = fresh("b");
        p.gear_setup_do("start", now);
        p.note_clipboard(&a);
        p.note_clipboard(&a);
        p.gear_setup_do("twin", now);
        assert_eq!(hands(&p), two("Eins", "Eins"));
        // Set up a second time with both: each stays, no question.
        p.gear_setup_do("stop", now);
        p.gear_setup_do("start", now);
        p.note_clipboard(&a);
        p.note_clipboard(&a);
        assert_eq!(hands(&p), two("Eins", "Eins"));
        assert!(p.state_json(now)["gearSetup"]["twin"].is_null());
        // Without the setup: nothing known – no verdict, said so; one click keeps it left, the next one right.
        let mut p = fresh("c");
        assert!(p.note_clipboard(&a));
        assert_eq!(p.item_card().unwrap()["worn"]["has"], false);
        p.wear_item(0, None);
        assert_eq!(hands(&p), (Some("Eins".into()), None));
        assert!(p.note_clipboard(&c));
        let w = p.item_card().unwrap()["worn"].clone();
        assert_eq!((w["unknown"].as_u64(), w["compare"]["verdict"].as_str(), w["empty"].as_bool()), (Some(2), Some("better"), Some(false)), "{w}");
        // Worse than the one known, the other hand unknown: no „verkaufen“ as if it were sure.
        let mid = |n: &str, v: u32| format!("Gegenstandsklasse: Ringe\nSeltenheit: Selten\n{n}\nEisenring\n--------\nGegenstandsstufe: 30\n--------\n+{v} zu maximalem Leben\n+{}% zu Feuerwiderstand\n+{}% zu Kältewiderstand\n", v / 2, v / 2);
        let mut q = fresh("d");
        assert!(q.note_clipboard(&mid("Gut", 70)));
        q.wear_item(0, None);
        assert!(q.note_clipboard(&mid("Mittel", 44)));
        let j = q.item_json();
        assert_eq!((j["item"]["worn"]["compare"]["verdict"].as_str(), j["rec"]["head"].as_str()), (Some("worse"), Some("wearEmpty")), "{}", j["rec"]);
        assert!(p.note_clipboard(&b));
        p.wear_item(0, None);
        assert_eq!(hands(&p), two("Eins", "Zwei"));
        // „Doch linker Ring?“: they change over. A better one takes the weaker one's hand, and that comes back with „Doch …?“.
        p.wear_other();
        assert_eq!(hands(&p), two("Zwei", "Eins"));
        assert!(p.note_clipboard(&c));
        assert_eq!(p.item_card().unwrap()["worn"]["best"], 2, "Eins (+20) is the weaker one");
        p.wear_item(0, None);
        assert_eq!(hands(&p), two("Zwei", "Drei"));
        p.wear_other();
        assert_eq!(hands(&p), two("Drei", "Eins"));
        p.wear_other();
        assert_eq!(hands(&p), two("Zwei", "Drei"));
        // The page: the plain words for a place not known, with what to do, in three languages.
        let page = include_str!("item.html");
        for k in ["topAsk: \"Für diesen Platz kenne ich dein Item noch nicht", "topAsk: \"I don’t know your item for this place yet", "topAsk: \"Je ne connais pas encore ta pièce pour cet emplacement"] {
            assert!(page.contains(k), "{k}");
        }
    }

    /// 2.3.2: who kept wrong or doubled rings in 2.3.0 or 2.3.1 puts them right with one Ctrl+C – nothing is deleted by itself.
    #[test]
    fn rings_kept_wrong_before_are_put_right_with_one_copy() {
        let now = crate::clock::now_ms();
        let ring = |n: &str, life: u32| format!("Gegenstandsklasse: Ringe\nSeltenheit: Selten\n{n}\nEisenring\n--------\nGegenstandsstufe: 30\n--------\n+{life} zu maximalem Leben\n");
        let (a, b, old, c) = (ring("Eins", 20), ring("Zwei", 30), ring("Alt", 25), ring("Drei", 5));
        let kept = |n: &str, left: &str, right: &str| {
            let mut p = Poe2::for_test();
            p.dir = p.dir.join(format!("eigen-ringe-alt-{n}"));
            let _ = std::fs::create_dir_all(&p.dir);
            p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
            p.run.character = Some("Me".into());
            p.x.worn.insert("Me".into(), [("ringe#1".to_string(), left.to_string()), ("ringe#2".to_string(), right.to_string())].into());
            p
        };
        let hands = |p: &Poe2| {
            let n = |k: &str| p.x.worn["Me"].get(k).and_then(|t| items::parse(t)).map(|i| i.name).unwrap_or_default();
            [n("ringe#1"), n("ringe#2")]
        };
        // Doubled, in the setup: one copy of the real second ring – both are there, no click.
        let mut p = kept("a", &a, &a);
        p.gear_setup_do("start", now);
        assert_eq!(hands(&p), ["Eins", "Eins"], "nothing is deleted by itself");
        p.note_clipboard(&b);
        assert_eq!(hands(&p), ["Zwei", "Eins"]);
        p.gear_setup_do("other", now);
        assert_eq!(hands(&p), ["Eins", "Zwei"], "„Doch rechter Ring?“");
        // The first ring copied before the second: the same, in order.
        let mut p = kept("b", &a, &a);
        p.gear_setup_do("start", now);
        p.note_clipboard(&a);
        p.note_clipboard(&b);
        assert_eq!(hands(&p), ["Eins", "Zwei"]);
        // Doubled, outside the setup: another ring, better or worse – „Das ist mein rechter Ring“ is offered at once.
        for (n, r, name) in [("c", &b, "Zwei"), ("d", &c, "Drei")] {
            let mut p = kept(n, &a, &a);
            assert!(p.note_clipboard(r));
            let w = p.item_card().unwrap()["worn"].clone();
            assert_eq!((w["doubled"].as_bool(), w["unknown"].is_null(), w["empty"].as_bool()), (Some(true), true, Some(false)), "{w}");
            p.wear_item(2, None);
            assert_eq!(hands(&p), ["Eins", name]);
            assert_eq!(p.item_card().unwrap()["worn"]["doubled"], false);
        }
        // One of the two is wrong: the right one copied puts it right, „Doch …?“ brings the good one back.
        let mut p = kept("e", &a, &old);
        p.gear_setup_do("start", now);
        p.note_clipboard(&b);
        assert_eq!(hands(&p), ["Zwei", "Alt"]);
        p.gear_setup_do("other", now);
        assert_eq!(hands(&p), ["Eins", "Zwei"], "Eins is not lost");
        // Both wrong, both copied: both right.
        let mut p = kept("f", &old, &c);
        p.gear_setup_do("start", now);
        p.note_clipboard(&a);
        p.note_clipboard(&b);
        assert_eq!(hands(&p), ["Eins", "Zwei"]);
        p.gear_setup_do("other", now);
        assert_eq!(hands(&p), ["Zwei", "Eins"], "the two just copied change over");
        // Outside the setup the same with one click, and back.
        let mut p = kept("g", &a, &old);
        assert!(p.note_clipboard(&b));
        assert_eq!(p.item_card().unwrap()["worn"]["doubled"], false);
        p.wear_item(0, None);
        assert_eq!(hands(&p), ["Zwei", "Alt"], "the weaker one's hand");
        p.wear_other();
        assert_eq!(hands(&p), ["Eins", "Zwei"]);
        // The page offers it on top.
        let page = include_str!("item.html");
        assert!(page.contains("(w.empty || w.unknown || w.doubled)") && page.contains("(w.doubled ? 2 : 0)"));
    }

    /// 2.3.2: a place nothing is kept for is never called free – for every piece the plain words and what to do, in three languages.
    #[test]
    fn a_place_not_known_is_never_called_free() {
        for (n, text) in ["Helme", "Stiefel", "Amulette", "Gürtel", "Handschuhe", "Körperrüstungen", "Zauberstäbe", "Ringe"].iter().enumerate() {
            let mut p = Poe2::for_test();
            p.dir = p.dir.join(format!("eigen-platz-{n}"));
            let _ = std::fs::create_dir_all(&p.dir);
            p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
            p.run.character = Some("Me".into());
            assert!(p.note_clipboard(&format!("Gegenstandsklasse: {text}\nSeltenheit: Selten\nEins\nEtwas\n--------\nGegenstandsstufe: 30\n--------\n+20 zu maximalem Leben\n")), "{text}");
            let j = p.item_json();
            assert_eq!((j["item"]["worn"]["has"].as_bool(), j["rec"]["head"].as_str()), (Some(false), Some("wearEmpty")), "{text}: {}", j["rec"]);
        }
        let page = include_str!("item.html");
        for bad in ["– der Platz ist frei", "– the place is free", "emplacement est libre", "t.free)"] {
            assert!(!page.contains(bad), "{bad}");
        }
        for (ask, does) in [("Für diesen Platz kenne ich dein Item noch nicht", "Trägst du genau dieses? Drück 📌. Sonst: Fahr über dein angelegtes Teil, drück Strg+C, dann 📌."), ("I don’t know your item for this place yet", "Wearing exactly this one? Press 📌. Otherwise: hover over the piece you wear, press Ctrl+C, then 📌."), ("Je ne connais pas encore ta pièce pour cet emplacement", "Tu portes exactement celui-ci ? Appuie sur 📌. Sinon : survole ta pièce équipée, appuie sur Ctrl+C, puis 📌.")] {
            assert!(page.contains(&format!("topAsk: \"{ask}\"")) && page.contains(&format!("askWear: \"{does}\"")), "{ask}");
        }
    }

    /// 2.4.0: eight bosses of acts 3 and 4 are optional (game data 1.0.1). Shown so with the data as they are, with loyd.gg's
    /// new field, and never against it; ticks, the total, the act times and the boss box stay.
    #[test]
    fn eight_more_bosses_are_optional_with_old_and_new_data() {
        let ids = route::known_optional();
        assert_eq!(ids.len(), 8);
        let f = route::Fields::load(std::path::Path::new(""));
        let old = route::BUILT_IN_ROUTE.to_string();
        let with = |v: bool| {
            let mut j: serde_json::Value = serde_json::from_str(&old).unwrap();
            for act in j["acts"].as_array_mut().unwrap() {
                for a in act["areas"].as_array_mut().into_iter().flatten() {
                    for s in a["steps"].as_array_mut().into_iter().flatten() {
                        if ids.iter().any(|i| s["id"] == i.as_str()) {
                            s["optional"] = json!(v);
                        }
                    }
                }
            }
            j.to_string()
        };
        // bosses.json as loyd.gg has it: `optional: false` for each of them.
        let bosses = |v: Option<bool>| {
            let list: Vec<_> = ids.iter().map(|i| {
                let mut b = json!({ "id": i, "name": { "de": i, "en": i }, "dmg": [], "attacks": [] });
                if let Some(v) = v {
                    b["optional"] = json!(v);
                }
                b
            }).collect();
            bosses::Bosses::parse(&json!({ "bosses": list }).to_string(), &bosses::Fields::load(std::path::Path::new("")), "https://loyd.gg").unwrap()
        };
        let mut totals = Vec::new();
        for (text, b, want) in [(old.clone(), bosses(Some(false)), true), (old.clone(), bosses(None), true), (with(true), bosses(Some(false)), true), (with(true), bosses(Some(true)), true), (with(false), bosses(Some(true)), false)] {
            let mut p = Poe2::for_test();
            p.run.character = Some("Me".into());
            // Ticked by the app (2.3.1 did it on the way) and by hand: stays.
            p.progress.set("Me", &ids[0], true);
            p.set_route(route::Route::from_json(&text, &f).unwrap(), "test");
            p.bosses = b;
            assert!(p.progress.done("Me", &ids[0]));
            totals.push(p.progress.count("Me", &p.route));
            for id in &ids {
                let a = p.route.areas.iter().find(|a| a.steps.iter().any(|s| s.id == *id)).unwrap().clone();
                assert_eq!(a.boss, !want, "{id}");
                p.run.area_id = Some(a.id.clone());
                p.run.area_name = None;
                let j = p.area_json();
                assert_eq!(j["bossBox"][0]["optional"], want, "{id}: the box follows the route");
                assert!(p.part_relevant("boss") && p.x.layout.fits_only("boss"), "{id}: the boss overlay still comes");
                let g = p.area_map_json().to_string();
                assert!(!g.contains("\"kind\":\"skip\",\"nr\":null,\"side\":null,\"text\":null"), "{id}: never „skip the whole area“: {g}");
            }
            // Past them all: only needed steps are ticked by the app.
            let last = p.route.areas.iter().rposition(|a| a.act == 4).unwrap();
            p.run.area_id = Some(p.route.areas[last + 1].id.clone());
            p.catch_up();
            assert_eq!(p.progress.done("Me", &ids[7]), !want);
        }
        assert!(totals.windows(2).all(|w| w[0] == w[1]), "the count is the same: {totals:?}");
    }

    /// 2.1.31: two rings (and two weapon sets): compared with both, the one to
    /// replace suggested; a free place first.
    #[test]
    fn two_rings_and_two_weapon_sets() {
        let mut p = Poe2::for_test();
        p.run.character = Some("Ich".into());
        let ring = |life: u32| format!("Item Class: Rings
Rarity: Rare
X
Iron Ring
--------
Item Level: 50
--------
+{life} to maximum Life
");
        assert!(p.note_clipboard(&ring(20)));
        let w = &p.item.as_ref().unwrap()["worn"];
        assert_eq!((w["twice"].as_str(), w["best"].as_u64(), w["has"].as_bool()), (Some("ring"), Some(1), Some(false)));
        p.wear_item(1, None);
        assert!(p.note_clipboard(&ring(30)));
        // 2.3.2 (report #49): compared with the ring known, the other hand said to be unknown – never „the place is free“.
        let w = &p.item.as_ref().unwrap()["worn"];
        assert_eq!((w["best"].as_u64(), w["unknown"].as_u64(), w["empty"].as_bool(), w["compare"]["verdict"].as_str()), (Some(1), Some(2), Some(false), Some("same")), "{w}");
        p.wear_item(2, None);
        assert!(p.note_clipboard(&ring(60)));
        let w = &p.item.as_ref().unwrap()["worn"];
        assert_eq!((w["places"][0].as_bool(), w["places"][1].as_bool(), w["best"].as_u64()), (Some(true), Some(true), Some(1)), "replace the weaker one (left, +20): {w}");
        // The one worn on the right: known as that.
        assert!(p.note_clipboard(&ring(30)));
        assert_eq!((p.item.as_ref().unwrap()["worn"]["same"].as_bool(), p.item.as_ref().unwrap()["worn"]["sameAt"].as_u64()), (Some(true), Some(2)));
        // A weapon (attacks per second): two weapon sets.
        assert!(p.note_clipboard("Item Class: Bows
Rarity: Rare
X
Shortbow
--------
Physical Damage: 5-10
Attacks per Second: 1.20
--------
Item Level: 10
--------
+10 to Dexterity
"));
        assert_eq!(p.item.as_ref().unwrap()["worn"]["twice"], "set");
        // Boots: one place.
        assert!(p.note_clipboard("Item Class: Boots
Rarity: Rare
X
Laced Boots
--------
Item Level: 10
--------
+10 to maximum Life
"));
        assert!(p.item.as_ref().unwrap()["worn"]["twice"].is_null());
    }

    /// 2.1.38c (Loyd's test): minion witch, weapon set 1 = sceptre + shield, set 2 empty; a
    /// spear (lightning, mana per kill) was "≈ Teilweise" on top and "Anlegen – der Platz
    /// ist frei … Waffen-Set 2" below. Now: compared with set 1, the wrong kind is sold,
    /// top and recommendation agree – with and without a build; a fitting sceptre is worn.
    #[test]
    fn a_spear_for_a_minion_witch_is_not_worn() {
        // Its own folder: other tests read the shared test folder's worn file at the same time.
        let own = |p: &mut Poe2, n: &str| {
            p.dir = std::env::temp_dir().join(format!("loyd-poe2-spear-{}-{n}", std::process::id()));
            let _ = std::fs::create_dir_all(&p.dir);
        };
        let sceptre = |n: u32| format!("Gegenstandsklasse: Zepter\nSeltenheit: Magisch\nRunen-Weber\n--------\nErfordert: Stufe 10, 20 Int\n--------\nGegenstandsstufe: 12\n--------\n+{n} zu maximalem Leben\n");
        let shield = "Gegenstandsklasse: Schilde\nSeltenheit: Normal\nHolzschild\n--------\nBlockchance: 20%\n--------\nGegenstandsstufe: 8\n--------\n";
        let spear = "Gegenstandsklasse: Speere\nSeltenheit: Magisch\nSummender Hartholz-Speer der Aufnahme\n--------\nBlitzschaden: 2-30\nAngriffe pro Sekunde: 1,50\n--------\nErfordert: Stufe 12, 20 Ges\n--------\nGegenstandsstufe: 14\n--------\nErhält 4 Mana pro getötetem Gegner\n";
        for with_build in [true, false] {
            let mut p = Poe2::for_test();
            p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
            p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
            p.run.character = Some("Me".into());
            p.run.class = Some("Hexe".into());
            own(&mut p, if with_build { "b" } else { "n" });
            if with_build {
                p.picks.insert("Me".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
            }
            assert!(p.note_clipboard(&sceptre(10)));
            p.wear_item(1, None);
            assert!(p.note_clipboard(shield));
            p.wear_item(1, None);
            // The spear: against weapon set 1 (not the empty set 2), the wrong kind – sold.
            assert!(p.note_clipboard(spear));
            let it = p.item.as_ref().unwrap().clone();
            assert_eq!((it["worn"]["best"].as_u64(), it["worn"]["empty"].as_bool()), (Some(1), Some(false)), "set 1, not the empty set 2: {}", it["worn"]);
            assert_eq!(it["weaponFits"], false, "{with_build}: {it}");
            let rec = p.item_json()["rec"].clone();
            assert!(["sell", "trade"].contains(&rec["v"].as_str().unwrap()), "{with_build}: {rec}");
            assert_eq!(rec["why"], "weaponNoFit");
            if with_build {
                assert_eq!(rec["top"], "bad", "top and recommendation agree");
            }
            // A better sceptre: worn – and the top says so too.
            assert!(p.note_clipboard(&sceptre(60)));
            let rec = p.item_json()["rec"].clone();
            assert_eq!(rec["v"], "wear", "{with_build}: {rec}");
            assert!(matches!(rec["top"].as_str(), None | Some("good") | Some("now")), "{rec}");
        }
        // Both sets empty: the place is free – still only for a kind the build uses.
        let mut p = Poe2::for_test();
        p.item_stats = items::Stats::parse(items::BUILT_IN).unwrap();
        p.builds = builds::Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        own(&mut p, "e");
        p.run.character = Some("Me".into());
        p.picks.insert("Me".into(), builds::Pick { slug: Some("minion-army-infernalist".into()), ..Default::default() });
        assert!(p.note_clipboard(spear));
        assert_ne!(p.item_json()["rec"]["v"], "wear");
        assert!(p.note_clipboard(&sceptre(10)));
        assert_eq!(p.item_json()["rec"]["v"], "wear");
        // A pure strength armour for a witch on a free place: not "Platz frei – anlegen".
        assert!(p.note_clipboard("Gegenstandsklasse: Körperrüstungen\nSeltenheit: Magisch\nPlattenrüstung des Bären\n--------\nRüstung: 120\n--------\nErfordert: Stufe 12, 30 Stä\n--------\nGegenstandsstufe: 14\n--------\n+20 zu maximalem Leben\n"));
        let rec = p.item_json()["rec"].clone();
        assert_ne!(rec["v"], "wear", "{rec}");
        assert!(rec["top"] != "part" || rec["v"] != "wear");
    }

    /// 2.1.31: a waystone checked, then its map run: the card's map line
    /// knows the verdict; the endgame plan ticks the first map by itself.
    #[test]
    fn waystone_map_and_endgame_plan() {
        let mut p = Poe2::for_test();
        p.x.endgame = endgame::Plan::parse(endgame::BUILT_IN).unwrap();
        p.run.character = Some("Ich".into());
        assert!(p.endgame_json().is_null(), "mid-campaign: no plan yet");
        assert!(p.note_clipboard("Item Class: Waystones\nRarity: Magic\nWaystone (Tier 9)\n--------\nItem Level: 74\n--------\nPlayers have 40% less Recovery Rate of Life and Energy Shield\n"));
        assert_eq!(p.item.as_ref().unwrap()["waystone"]["verdict"], "danger");
        let now = crate::clock::now_ms();
        assert!(p.map_event(&parser::Event::Area { id: "MapBluff".into(), level: 72 }, now));
        assert!(p.map_event(&parser::Event::Death { name: "Ich".into() }, now + 1000));
        assert!(!p.map_event(&parser::Event::Death { name: "Jemand".into() }, now + 2000), "another player's death");
        let s = p.state_json(now + 60_000);
        assert_eq!((s["maps"]["now"]["verdict"].as_str(), s["maps"]["now"]["deaths"].as_u64()), (Some("danger"), Some(1)), "{}", s["maps"]);
        let plan = &s["endgame"];
        let first = plan["steps"].as_array().unwrap().iter().find(|x| x["id"] == "firstMap").unwrap();
        assert_eq!(first["done"], true);
        p.endgame_do("tick", "res");
        assert_eq!(p.endgame_json()["done"], 3, "first map, area level 70+, resistances by hand");
        p.endgame_do("tick", "unknown");
        p.endgame_do("hide", "");
        assert!(p.endgame_json().is_null());
        // The area line: a map the route does not have shows its name.
        p.run.area_id = Some("MapSwampTower".into());
        let a = p.area_json();
        assert_eq!((a["map"].as_bool(), a["name"].as_str()), (Some(true), Some("Swamp Tower")));
    }
}

const ITEM_LABEL: &str = "loyd-poe2-item";
const ITEM_WIDTH: f64 = 340.0;

/// The item window: beside the card, takes clicks (its own buttons), hidden
/// until an item is copied.
fn create_item_window(app: &tauri::AppHandle, port: u16) {
    let Ok(url) = format!("http://127.0.0.1:{port}/poe2/item").parse() else { return };
    // created once (at the start, `start`) – 2.1.47: never a second one.
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, ITEM_LABEL, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
    .title("loyd.gg Overlay — Item-Check")
    .inner_size(ITEM_WIDTH, 300.0)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focused(false)
    .visible(false)
    .build();
    if let Err(e) = built {
        crate::loyd::diag::line(&format!("item window: not created: {e}"));
    }
}

/// 2.1.37b: where the item window may be – the left half of the screen (the
/// game's inventory opens on the right), all of it in sight. `at`: wanted top
/// left; `size`: its size; `screen`: the monitor (x, y, w, h). Physical px.
/// 2.1.50 (NACHTEST 50b-6): the screen without the taskbar – the item window ends above it.
#[cfg(feature = "desktop")]
fn work_rect(m: &tauri::Monitor) -> (i32, i32, i32, i32) {
    let a = m.work_area();
    (a.position.x, a.position.y, a.size.width as i32, a.size.height as i32)
}

pub fn item_spot(at: (i32, i32), size: (i32, i32), screen: (i32, i32, i32, i32)) -> (i32, i32) {
    let (sx, sy, sw, sh) = screen;
    let (w, h) = (size.0.min(sw), size.1.min(sh));
    // 2.1.37c: in the left third (the middle with the character stays free); a
    // window wider than that: the left half (the inventory's half stays free).
    let max_x = if w <= sw / 3 { sx + sw / 3 - w } else if w <= sw / 2 { sx + sw / 2 - w } else { sx + sw - w };
    (at.0.clamp(sx, max_x.max(sx)), at.1.clamp(sy, (sy + sh - h).max(sy)))
}

/// Where the item window shows: beside the card (its right, still on the left
/// half), 2.1.37 with part windows where it was moved to, else beside the part
/// used last; 2.1.37b always whole on the screen and on its left half.
fn item_place(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>, w: &tauri::WebviewWindow) {
    use tauri::Manager;
    let (windows, kept) = { let s = state.lock(); (s.x.layout.windows(), s.x.layout.places.get(parts::ITEM).copied()) };
    let size = w.outer_size().map(|s| (s.width as i32, s.height as i32)).unwrap_or((ITEM_WIDTH as i32, 300));
    // 2.3.1: on the screen the game is on (it always came on the primary one – with the game on the second: „kein Fenster“).
    let Some(m) = parts::game_monitor(w) else { return };
    let screen = work_rect(&m);
    let gap = (6.0 * m.scale_factor()) as i32;
    let anchor = if windows {
        // Moved by hand: there (whole on the screen).
        if let Some(p) = kept {
            let (x, y) = item_spot(p, size, screen);
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
            return;
        }
        parts::anchor_rect(app, *LAST_PART.lock())
    } else {
        app.get_webview_window(WINDOW_LABEL).and_then(|c| Some((c.outer_position().ok()?, c.outer_size().ok()?))).map(|(p, s)| (p.x, p.y, s.width as i32, s.height as i32))
    };
    let at = match anchor {
        // On its right while that stays on the left half, else on its left, else at the edge.
        Some((ax, ay, aw, _)) if ax + aw + gap + size.0 <= screen.0 + screen.2 / 3 => (ax + aw + gap, ay),
        Some((ax, ay, _, _)) if ax - gap - size.0 >= screen.0 => (ax - gap - size.0, ay),
        Some((_, ay, _, _)) => (screen.0 + gap * 4, ay),
        None => (screen.0 + (screen.2 as f64 * 0.2) as i32, screen.1 + (screen.3 as f64 * 0.12) as i32),
    };
    let (x, y) = item_spot(at, size, screen);
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
}

fn item_op(app: &tauri::AppHandle, op: WindowOp) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(ITEM_LABEL) else { return };
    match op {
        // 2.1.37: with part windows its place is kept (not while "Fixieren").
        WindowOp::ItemDrag if STATE.get().is_some_and(|s| s.lock().x.layout.windows()) => {
            if let Some(state) = STATE.get() {
                parts::drag(app, state, parts::ITEM, false);
            }
        }
        WindowOp::ItemDrag => {
            let w = w.clone();
            std::thread::spawn(move || {
                drag_follow(&w, None);
                focus_game();
            });
        }
        // Only hidden; the state (the item) is cleared by the caller, which
        // holds it (taking it here locked the app, TEST-10).
        WindowOp::ItemClose => {
            let _ = w.hide();
            focus_game();
        }
        WindowOp::ItemHeight(h) => {
            // 2.1.37e: its height changes seldom (steady_height – the WebView2 resize leak).
            let f = w.scale_factor().unwrap_or(1.0).max(0.5);
            let now = w.outer_size().map(|z| z.height as f64 / f).unwrap_or(0.0);
            let want = steady_height(now, h.clamp(80.0, max_height(&w))).min(max_height(&w));
            if (want - now).abs() > 1.0 {
                let _ = w.set_size(tauri::LogicalSize::new(ITEM_WIDTH, want));
            }
            // 2.1.37b: taller now – still whole on the screen (TEST-29: it went past the bottom).
            if let (Ok(p), Ok(sz), Some(m)) = (w.outer_position(), w.outer_size(), w.current_monitor().ok().flatten()) {
                let screen = work_rect(&m);
                let (x, y) = item_spot((p.x, p.y), (sz.width as i32, sz.height as i32), screen);
                if (x, y) != (p.x, p.y) {
                    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
                }
            }
        }
        _ => {}
    }
}

/// Item-Check: while PoE2 is in front, a change of the clipboard to an item
/// text shows the item window beside the card. Esc or a click outside it
/// closes it. Only the clipboard is read (and only then); no key is caught.
#[cfg(windows)]
fn item_watch(app: tauri::AppHandle, state: Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let down = |k: u16| unsafe { GetAsyncKeyState(k as i32) } as u16 & 0x8000 != 0;
    let mut last_seq = unsafe { GetClipboardSequenceNumber() };
    // 2.3.1 (GGG: „once per manual key press“): the clipboard is read only for a Ctrl+C, once per press (itemback.rs).
    let mut copy = itemback::Copy::default();
    let mut sent_seen = 0i64;
    let mut hidden_told = false;
    let (mut esc_was, mut click_was) = (false, false);
    let mut demo_item = false;
    // Where the pointer was when the window came, and when it last touched it.
    let mut anchor: Option<(i32, i32)> = None;
    let mut touched = 0i64;
    let cursor = || {
        let mut c = POINT::default();
        unsafe { GetCursorPos(&mut c) }.ok().map(|_| (c.x, c.y))
    };
    // A made-up item from "Beispiel zeigen": open without the game.
    let mut example = false;
    loop {
        for _ in 0..4 {
            std::thread::sleep(Duration::from_millis(30));
            // The bit 1: pressed since the last look (a tap shorter than this round).
            let c = unsafe { GetAsyncKeyState(0x43) } as u16;
            let ctrl = down(VK_CONTROL.0);
            copy.keys(ctrl && c & 0x8000 != 0, ctrl && c & 1 != 0, crate::clock::now_ms());
        }
        let sent = COPY_SENT.load(std::sync::atomic::Ordering::SeqCst);
        if sent != sent_seen {
            sent_seen = sent;
            copy.sent(sent);
        }
        let Some(w) = app.get_webview_window(ITEM_LABEL) else { continue };
        let visible = w.is_visible().unwrap_or(false);
        let on = state.lock().item_check_on();
        if !visible {
            example = false;
        }
        // Umbau, Teil C: the Vorführ-Modus' item check (its example boots) – once after switching it on, or on the
        // main window's button; it stays until a click outside or Esc, and goes with the Vorführ-Modus.
        if demo::take_item_ask() && on {
            item_place(&app, &state, &w);
            let _ = w.show();
            example = true;
            demo_item = true;
            anchor = None;
            touched = crate::clock::now_ms();
            continue;
        }
        if !visible {
            demo_item = false;
        }
        let shown = EXAMPLE_ITEM.lock().take();
        if let Some(text) = shown.filter(|_| on) {
            // The example is no waystone of yours: the map tracker keeps the last real one.
            let noted = {
                let mut s = state.lock();
                let before = s.x.waystone_last.clone();
                s.x.next_is_example = true;
                let ok = s.note_clipboard(&text);
                s.x.next_is_example = false;
                s.x.waystone_last = before;
                ok
            };
            if noted {
                item_place(&app, &state, &w);
                let _ = w.show();
                example = true;
                anchor = None;
                touched = crate::clock::now_ms();
                continue;
            }
        }
        // 2.3.1: „Einschalten“ on the hint – the item copied a moment ago, now with its window (nothing is read again).
        let again = if on { ITEM_AGAIN.lock().take() } else { None };
        if let Some(text) = again {
            if state.lock().note_clipboard(&text) {
                after_copy(&state, false);
                item_place(&app, &state, &w);
                let _ = w.show();
                anchor = None;
                touched = crate::clock::now_ms();
                continue;
            }
        }
        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq != last_seq {
            last_seq = seq;
            let now = crate::clock::now_ms();
            let game = crate::loyd::games::poe2_in_front();
            // PoE2 started as administrator: Windows shows no program without those rights its keys. Not read then (no key
            // press seen) – but said once, instead of silence.
            if game && on && !hidden_told && !copy.may_read(now) && crate::loyd::games::poe2_keys_hidden() {
                hidden_told = true;
                crate::loyd::diag::line("item check: PoE2 runs as administrator – its keys cannot be seen");
                let mut s = state.lock();
                let text = itemback::admin_words(&language(&s.dir)).to_string();
                s.push_note(text, "info", 12_000, now);
            }
            if game && copy.may_read(now) {
                if let Some(text) = clipboard_text() {
                    copy.read();
                    if state.lock().note_copy(&text, on) {
                        // 2.1.48: a price only for the price key's copy; else the button offers it.
                        after_copy(&state, price_key_pressed(crate::clock::now_ms()));
                        item_place(&app, &state, &w);
                        let _ = w.show();
                        focus_game();
                        anchor = cursor();
                        touched = crate::clock::now_ms();
                    }
                }
            }
        }
        let (esc, click) = (down(VK_ESCAPE.0), down(VK_LBUTTON.0));
        if visible {
            let mut close = (esc && !esc_was) || !on || (!game_running() && !example) || (demo_item && !demo::on());
            if click && !click_was {
                let mut c = POINT::default();
                let inside = unsafe { GetCursorPos(&mut c) }.is_ok()
                    && matches!((w.outer_position(), w.outer_size()), (Ok(p), Ok(sz)) if c.x >= p.x && c.y >= p.y && c.x < p.x + sz.width as i32 && c.y < p.y + sz.height as i32);
                close |= !inside;
            }
            // By itself: the pointer moved well away (not towards the window),
            // or ITEM_IDLE_MS without touching it. On the window: stays.
            if let (Some(c), Ok(p), Ok(sz)) = (cursor(), w.outer_position(), w.outer_size()) {
                let rect = (p.x, p.y, p.x + sz.width as i32, p.y + sz.height as i32);
                let now = crate::clock::now_ms();
                let pending = state.lock().x.item_price.as_ref().is_some_and(|p| p["state"] == "loading" || p["state"] == "wait");
                if pending {
                    touched = now;
                }
                if inside_rect(c, rect) {
                    touched = now;
                    anchor = None;
                } else {
                    close |= now - touched > ITEM_IDLE_MS && !demo_item;
                    if let Some(a) = anchor {
                        close |= moved_away(a, c, rect);
                    }
                }
            }
            if close {
                let _ = w.hide();
                state.lock().item = None;
            }
        }
        (esc_was, click_was) = (esc, click);
    }
}

/// The clipboard text (Unicode), if it holds one.
#[cfg(windows)]
fn clipboard_text() -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        IsClipboardFormatAvailable(CF_UNICODETEXT).ok()?;
        let mut open = false;
        for _ in 0..5 {
            if OpenClipboard(None).is_ok() {
                open = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !open {
            return None;
        }
        let text = (|| {
            let h = GetClipboardData(CF_UNICODETEXT).ok()?;
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut len = 0;
            while len < 20_000 && *p.add(len) != 0 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            let _ = GlobalUnlock(g);
            Some(s)
        })();
        let _ = CloseClipboard();
        text
    }
}
