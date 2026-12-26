//! 2.1.50 "Weniger ist mehr": a new install starts lean – "Einfach" with only two things,
//! "Was jetzt?" (the quest window, one line) and the item check on a key press. Every other
//! note is switched off in the settings (each one can be switched on again, "Funktionen" →
//! "✨ Alles einschalten" does all at once). Who played before keeps everything as it was:
//! nothing here runs for an existing install.
//!
//! In the first hour of play (from the first start of a new install) the notes over the game
//! come one after another: at most one new one every few minutes. Danger (the dodge notes)
//! and our own notes (live, update, the answer to a report) never wait.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::path::Path;

/// What a new install has off (each "true" unless "false"; Einstellungen → Spiele).
pub const OFF_KEYS: [&str; 11] = [
    "loyd.poe2.bestTimes",
    "loyd.poe2.callouts",
    "loyd.poe2.missWarn",
    "loyd.poe2.levelWarn",
    "loyd.poe2.hintTrial",
    "loyd.poe2.hintBoots",
    "loyd.poe2.hintLeague",
    "loyd.poe2.hintGold",
    "loyd.poe2.loydRace",
    "loyd.poe2.tips",
    "loyd.poe2.trade",
];
/// The parts of a lean "Einfach": "Was jetzt?" and the item window.
/// Umbau 4 (Loyd: new users see only the most important ones): the set „Einsteiger“.
pub const PARTS: [&str; 6] = super::parts::SET_BEGINNER;
/// When the new install was first started (unix ms): the first hour counts from there.
pub const FIRST_KEY: &str = "loyd.poe2.firstStartAt";
/// "Mehr Funktionen? → Funktionen" shown and closed (once).
pub const MORE_KEY: &str = "loyd.poe2.moreHint";
/// The first hour, and the gap between two notes in it.
pub const FIRST_HOUR_MS: i64 = 60 * 60_000;
pub const GAP_MS: i64 = 4 * 60_000;
/// "Mehr Funktionen?": after this much time from the first start, or the third item check.
pub const MORE_AFTER_MS: i64 = 15 * 60_000;
pub const MORE_AFTER_CHECKS: u32 = 3;

/// The first start of a new install: its notes off (only those not set yet), the hour's start.
pub fn apply(dir: &Path, now: i64) {
    for k in OFF_KEYS {
        if super::setting(dir, k).is_none() {
            super::set_setting(k, "false");
        }
    }
    if super::setting(dir, FIRST_KEY).is_none() {
        super::set_setting(FIRST_KEY, &now.to_string());
    }
}

/// "✨ Alles einschalten": every note on, the windows of a normal "Einfach".
pub fn all_on(layout: &mut super::parts::Layout) {
    for k in OFF_KEYS {
        super::set_setting(k, "true");
    }
    super::set_setting(MORE_KEY, "true");
    layout.lean = false;
    layout.on.clear();
}

/// 2.1.51 (TikTok players: "nur Quest und Boss", they saw the full app in the videos): the first
/// start's choice. „Alles anzeigen (wie im Video)“ (the default): Profi – every window – with every
/// note on; „Einfach (nur das Wichtigste)“: Einfach – a new install's stays lean. The card's mode back.
pub fn first_look(layout: &mut super::parts::Layout, simple: bool) -> &'static str {
    if simple {
        layout.set_preset("simple");
        return "simple";
    }
    layout.set_preset("pro");
    all_on(layout);
    "pro"
}

/// 2.1.53: the one look at the Build-Begleiter below was taken (once per install).
pub const BUILD_BACK_KEY: &str = "loyd.poe2.buildBackOn";

/// 2.1.53 (Gikgantis, since 2.1.50: „Build wählen“ and „Passivbaum“ did nothing): `apply` switched the
/// Build-Begleiter off for a lean start; who left „Einfach“ another way than „✨ Alles einschalten“ (the knob's
/// menu, a preset) kept it off – the build window showed, its buttons did nothing. Once: on again, when the
/// install started lean (`FIRST_KEY`), it is off and the view is no lean „Einfach“ any more.
pub fn build_back_on(lean_now: bool, build: Option<&str>, lean_start: bool) -> bool {
    lean_start && !lean_now && build == Some("false")
}

/// In the first hour of a new install (from its first start).
pub fn first_hour(first: Option<i64>, now: i64) -> bool {
    first.is_some_and(|f| now >= f && now - f < FIRST_HOUR_MS)
}

/// Which notes wait their turn in the first hour: tips and milestones, not danger, not ours.
pub fn waits(kind: &str) -> bool {
    !matches!(kind, "live" | "reply" | "update" | "warn")
}

/// When a waiting note may show: not before `GAP_MS` after the last one of its kind began.
pub fn start_at(last_from: Option<i64>, queue_end: i64, now: i64) -> i64 {
    queue_end.max(now).max(last_from.map_or(i64::MIN, |l| l + GAP_MS))
}

/// "Mehr Funktionen? → Funktionen": lean, not closed yet, and 15 minutes or 3 item checks on.
pub fn more_due(lean: bool, closed: bool, first: Option<i64>, checks: u32, now: i64) -> bool {
    lean && !closed && (checks >= MORE_AFTER_CHECKS || first.is_some_and(|f| now - f >= MORE_AFTER_MS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_build_companion_comes_back_once_for_a_lean_start_that_left_einfach() {
        // Gikgantis: a new install of 2.1.50 (lean), the windows switched on by hand, the Begleiter still off.
        assert!(build_back_on(false, Some("false"), true));
        assert!(!build_back_on(true, Some("false"), true), "still lean „Einfach“: stays as it is");
        assert!(!build_back_on(false, Some("false"), false), "an install from before 2.1.50 – switched off by the player");
        assert!(!build_back_on(false, Some("true"), true) && !build_back_on(false, None, true));
        // Umbau 4: a new install starts with „Dein Build“ on (the set „Einsteiger“) – the Begleiter is no longer switched off.
        assert!(!OFF_KEYS.contains(&super::super::builds::KEY));
        let src = include_str!("mod.rs");
        assert!(src.contains("} else if setting(&dir, lean::BUILD_BACK_KEY).is_none() {") && src.contains("set_setting(lean::BUILD_BACK_KEY, \"true\");"), "once per install");
    }

    #[test]
    fn a_new_install_starts_lean_and_notes_wait_in_the_first_hour() {
        // The settings switched off exist in the settings page (each can be switched on again).
        let js = include_str!("../settings.html");
        for k in OFF_KEYS {
            assert!(js.contains(&format!("[\"{k}\", true,")), "{k} is not in the settings page");
        }
        assert!(!OFF_KEYS.contains(&"loyd.poe2.itemCheck") && !OFF_KEYS.contains(&"loyd.poe2.price") && !OFF_KEYS.contains(&"loyd.live"), "the item check and Loyd's live note stay on");
        // The first hour; the gap between two notes.
        assert!(first_hour(Some(1_000), 1_000 + FIRST_HOUR_MS - 1) && !first_hour(Some(1_000), 1_000 + FIRST_HOUR_MS) && !first_hour(None, 5));
        assert_eq!(start_at(None, 0, 100), 100);
        assert_eq!(start_at(Some(100), 0, 200), 100 + GAP_MS);
        assert_eq!(start_at(Some(0), GAP_MS + 9, 50), GAP_MS + 9, "after the one waiting before it");
        assert!(waits("info") && waits("milestone") && waits("miss") && !waits("live") && !waits("update") && !waits("reply") && !waits("warn"));
        // "Mehr Funktionen?": 15 minutes or the third item check; once; only lean.
        assert!(!more_due(true, false, Some(0), 2, MORE_AFTER_MS - 1));
        assert!(more_due(true, false, Some(0), 3, 10) && more_due(true, false, Some(0), 0, MORE_AFTER_MS));
        assert!(!more_due(false, false, Some(0), 9, MORE_AFTER_MS) && !more_due(true, true, Some(0), 9, MORE_AFTER_MS));
    }

    /// 2.1.51 (TikTok players lost in Einfach): the first start's choice. „Alles anzeigen (wie im Video)“
    /// opens everything – Profi's windows and every note; „Einfach“ keeps a new install lean.
    #[test]
    fn the_first_start_choice_shows_everything_or_the_essentials() {
        use super::super::parts::{Layout, preset_parts};
        let fresh = || Layout { preset: "simple".into(), lean: true, ..Layout::default() };
        let mut all = fresh();
        assert_eq!(first_look(&mut all, false), "pro");
        assert!(!all.is_lean() && all.preset == "pro");
        for p in preset_parts("pro") {
            assert!(all.is_on(p), "{p} shows with „Alles anzeigen“");
        }
        assert!(all.is_on("build") && all.is_on("map") && all.is_on("times"));
        let mut simple = fresh();
        assert_eq!(first_look(&mut simple, true), "simple");
        assert!(simple.is_lean() && simple.is_on("quest") && simple.is_on("build") && simple.is_on("gems") && !simple.is_on("map"), "Einfach: the set „Einsteiger“");
        // An install from before (asked again): Einfach as it always was.
        let mut before = Layout { preset: "pro".into(), ..Layout::default() };
        first_look(&mut before, true);
        assert!(!before.is_lean() && before.is_on("boss"));
        // The panel: two large buttons, „Alles anzeigen“ marked and the default (also when skipped on a new install).
        let panel = include_str!("../panel.html");
        assert!(panel.contains("look = \"all\", tallest = 0;"));
        assert!(panel.contains("[[\"all\", x.lAll, x.lAllT, 9], [\"simple\", x.lSimple, x.lSimpleT, 2]]"));
        assert!(panel.contains("${k === \"all\" ? \" rec\" : \"\"}") && panel.contains("<span class=\"recb\">"));
        assert!(panel.contains("$(\"skip\").onclick = async () => { if (s.fresh) await pickLook(); call(\"/panel/setup?do=skip\"); };"));
        assert!(panel.contains("/poe2/layout?do=firstLook&v="));
        assert!(include_str!("server.rs").contains("\"fresh\": crate::loyd::new_install()"));
        // Three languages, each its own words (no German left in EN/FR, no English in DE/FR).
        let value = |lang: &str, key: &str| -> String {
            let block = &panel[panel.find(&format!("\n  {lang}: {{ catAll: ")).unwrap_or_else(|| panic!("{lang}"))..];
            let at = block.find(&format!(" {key}: \"")).unwrap_or_else(|| panic!("{lang} {key}")) + key.len() + 4;
            block[at..].split('"').next().unwrap_or("").to_string()
        };
        assert_eq!(value("de", "lAll"), "Alles anzeigen (wie im Video)");
        assert_eq!(value("de", "lSimple"), "Einfach (nur das Wichtigste)");
        assert_eq!(value("en", "lAll"), "Show everything (like in the video)");
        assert_eq!(value("fr", "lAll"), "Tout afficher (comme dans la vidéo)");
        for key in ["qLook", "qLookT", "lAll", "lAllT", "lSimple", "lSimpleT"] {
            let (de, en, fr) = (value("de", key), value("en", key), value("fr", key));
            assert!(de != en && de != fr && en != fr, "{key}: three languages");
            for w in ["Alles", "Einfach", "anzeigen", "Funktionen", "Wichtigste", "Hinweise"] {
                assert!(!en.contains(w) && !fr.contains(w), "{key}: German word {w} in EN/FR");
            }
            for w in ["everything", "Simple (only", "Features", "notes"] {
                assert!(!de.contains(w) && !fr.contains(w), "{key}: English word {w} in DE/FR");
            }
        }
        // The window keeps the place where it is changed honest: ✨ Funktionen (Fenster, „Alles einschalten“).
        assert!(value("de", "qLookT").contains("✨ Funktionen") && value("en", "qLookT").contains("✨ Features") && value("fr", "qLookT").contains("✨ Fonctions"));
        assert!(!panel.to_lowercase().contains("bann"));
    }

    /// 2.1.51: Einfach keeps a small „Mehr Funktionen: ✨ Funktionen“ – always, no ×, while „Danach“ is folded.
    #[test]
    fn einfach_always_says_where_the_rest_is() {
        let card = include_str!("page.html");
        assert!(card.contains("$(\"leanF\").hidden = !one || nextOpen;"));
        assert!(card.contains("<span class=\"lh\" id=\"leanMore\"></span><button class=\"mini hit\" id=\"leanFeat\""));
        assert!(!card.contains("id=\"moreX\"") && !card.contains("id=\"moreL\""), "no × – it stays");
        for (lang, want) in [("de", "Mehr Funktionen:"), ("en", "More features:"), ("fr", "Plus de fonctions :")] {
            let block = &card[card.find(&format!("\n  {lang}: {{")).unwrap()..];
            assert!(block.contains(&format!("moreHint: \"{want}\"")), "{lang}");
        }
    }

    /// 2.1.50: the item window – one verdict line on top, the price below, the rest under "Details ▾"
    /// (folded by default, kept in the app's settings); nothing taken out.
    #[test]
    fn the_item_window_says_one_line_first() {
        let page = include_str!("item.html");
        let at = |id: &str| page.find(&format!("id=\"{id}\"")).unwrap_or_else(|| panic!("{id} gone"));
        let det = at("det");
        assert!(at("top1") < at("price") && at("price") < at("dtog") && at("dtog") < det, "verdict, price, then Details");
        // 2.3.1: whether it fits the build and what is lost decide – above „Mehr“.
        assert!(at("price") < at("fit") && at("fit") < at("cmp") && at("cmp") < at("wearTop") && at("wearTop") < at("dtog"));
        for id in ["grants", "verdict", "craft", "wear", "gain", "mods"] {
            assert!(at(id) > det, "{id} is in the details (still there, folded)");
        }
        assert!(page.contains("<div id=\"det\" hidden>") && page.contains("detOpen = !!s.details") && page.contains("/poe2/cardset?k=loyd.poe2.itemMore"));
        for lang in ["de", "en", "fr"] {
            let block = &page[page.find(&format!("\n  {lang}: {{ topTrade: ")).unwrap_or_else(|| panic!("{lang}"))..];
            for k in ["topTrade", "topWorse", "topBetter", "more"] {
                assert!(block.lines().nth(1).unwrap_or("").contains(&format!("{k}: \"")), "{lang}: {k}");
            }
        }
        assert!(include_str!("server.rs").contains("super::ITEM_DETAILS_KEY => v == \"true\" || v == \"false\""));
        assert_eq!(super::super::ITEM_DETAILS_KEY, "loyd.poe2.itemMore");
    }

    /// 2.1.50 (Loyd's photo: grey scroll bar, heading cut, "Ungeschnittene Fer…"): every window as
    /// big as its content; names never cut; only a screen really too small scrolls – thin, our colours.
    #[test]
    fn windows_fit_their_content() {
        let ui = include_str!("../ui.css");
        assert!(ui.contains("::-webkit-scrollbar { width: 6px; height: 6px; }") && ui.contains("::-webkit-scrollbar-thumb { background: rgba(var(--accent-rgb), .42)"));
        assert!(include_str!("../settings.html").contains("<link rel=\"stylesheet\" href=\"/poe2/ui.css\">"), "the settings too");
        let panel = include_str!("../panel.html");
        assert!(panel.contains("white-space: normal; text-align: center; line-height: 1.25; overflow-wrap: anywhere;") && !panel.contains(".ftiles .lb { font-size: 11px !important; padding: 1px 6px; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }"));
        assert!(panel.contains("const FILTER_W = 660;") && panel.matches("&w=${FILTER_W}").count() == 2, "the loot filter window wide enough");
        assert!(panel.contains("refitT = [200, 700, 1500].map((ms) => setTimeout(refit, ms));") && panel.contains("document.fonts.ready.then"), "measured again once fonts are there");
        assert!(panel.contains("if (!sized || !m || getComputedStyle(m).overflowY !== \"auto\") return;"));
        assert!(panel.contains("body.wide3 .lparts { grid-template-columns: 1fr 1fr 1fr;"), "the windows' menu: three columns on a low screen");
        let item = include_str!("item.html");
        assert!(item.contains("body { height: 100vh; overflow-x: hidden; overflow-y: auto; }") && item.contains("getBoundingClientRect().bottom + document.body.scrollTop"));
    }

    /// 2.1.50 text diet: short lines by default, no technical word without its Mini-Info,
    /// the help lines only while they help.
    #[test]
    fn default_texts_stay_short() {
        let item = include_str!("item.html");
        let card = include_str!("page.html");
        let tips = include_str!("../tips.js");
        // One line each (about 45 characters fit the item window's width at 15 px).
        let value = |page: &str, lang: &str, key: &str| -> String {
            let block = &page[page.find(&format!("\n  {lang}: {{")).unwrap_or_else(|| panic!("{lang}"))..];
            let at = block.find(&format!(" {key}: \"")).unwrap_or_else(|| panic!("{lang} {key}")) + key.len() + 4;
            block[at..].split('"').next().unwrap_or("").to_string()
        };
        for lang in ["de", "en", "fr"] {
            for k in ["topTrade", "topWorse", "topBetter"] {
                let v = value(item, lang, k);
                assert!(v.chars().count() <= 45, "{lang} {k} too long: {v}");
            }
            assert!(value(card, lang, "moreHint").chars().count() <= 40);
            assert!(!value(item, lang, "pMost").to_lowercase().contains("edian"), "no \"Median\" on the price line");
        }
        assert!(tips.matches("\"itMedian\":").count() == 3, "the word in the Mini-Info, three languages");
        assert!(card.contains("(simple && c && c.done >= 3)"), "the marks' legend only for the first steps");
        assert!(card.contains("(simple && died === 0 ? b.tips.slice(0, 1) : b.tips)"), "Einfach: one boss tip, all after a death");
        assert!(item.contains("s.closeHint === false ? \"\" : t.close") && include_str!("mod.rs").contains("let close_hint = self.x.item_no <= 3;"));
    }
}
