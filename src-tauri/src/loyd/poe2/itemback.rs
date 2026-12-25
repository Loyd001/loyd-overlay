//! 2.3.1 (at least four players: „bei Strg+C kommt kein Fenster mehr“): the item check never falls silent by accident.
//! Found: a press on the chip „Item-Check“ in the Alt+E panel switched it off, nothing said so, and Ctrl+C then did
//! nothing at all. Here: switched on again once for everyone at the update (`back_on`), a small hint instead of silence
//! while it is off (`Hint`), and the rule for reading the clipboard (`Copy`): one look per key press, never by itself.
//!
//! Part of loyd-overlay. Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use super::parts::{ITEM, Layout, Profiles};

/// Set once the item check was switched on again at the update to 2.3.1 – never a second time.
pub const DONE_KEY: &str = "loyd.poe2.itemBack231";
/// The hint „Item-Check ist aus – einschalten?“ („Nicht mehr zeigen“: "false"; Settings → PoE2 turns it on again).
pub const HINT_KEY: &str = "loyd.poe2.itemOffHint";

/// How long the hint stays, how long it then keeps quiet, and how often it shows in one run of the app.
pub const HINT_SHOWN_MS: i64 = 12_000;
pub const HINT_GAP_MS: i64 = 10 * 60_000;
pub const HINT_TIMES: u32 = 3;

/// The update to 2.3.1, once: the item check on in the layout and in every kept profile. Returns (the layout changed,
/// the profiles changed); the caller sets its switch in the settings and keeps `DONE_KEY`.
pub fn back_on(lay: &mut Layout, profiles: &mut Profiles) -> (bool, bool) {
    let mut on = |l: &mut Layout| {
        let off = !l.is_on(ITEM);
        if off {
            l.set_on(ITEM, true);
        }
        off
    };
    let now = on(lay);
    let mut kept = false;
    for l in profiles.saved.values_mut() {
        kept |= on(l);
    }
    (now, kept)
}

/// The hint while the item check is off: shown until a time (0: not), when and how often it showed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hint {
    pub until: i64,
    last: Option<i64>,
    times: u32,
    /// The item copied while it is off, only in memory and only as long as the hint shows: „Einschalten“ shows it at
    /// once (nothing is read again).
    pub text: Option<String>,
}

impl Hint {
    /// An item was copied while the item check is off. Whether the hint shows (again) now.
    pub fn copied(&mut self, text: &str, now: i64, wanted: bool) -> bool {
        if !wanted {
            return false;
        }
        if self.shows(now) {
            self.text = Some(text.to_string());
            return true;
        }
        if self.times >= HINT_TIMES || self.last.is_some_and(|l| now - l < HINT_GAP_MS) {
            return false;
        }
        self.last = Some(now);
        self.times += 1;
        self.until = now + HINT_SHOWN_MS;
        self.text = Some(text.to_string());
        true
    }

    pub fn shows(&self, now: i64) -> bool {
        now < self.until
    }

    /// Answered or over; the item copied (for „Einschalten“).
    pub fn close(&mut self) -> Option<String> {
        self.until = 0;
        self.text.take()
    }
}

/// The hint's words (Ich-Form) and its two buttons.
pub fn hint_words(lang: &str) -> (&'static str, [&'static str; 2]) {
    match lang {
        "en" => ("Item check is off – shall I turn it on?", ["Turn on", "Don't show again"]),
        "fr" => ("La vérif. d’objet est désactivée – je l’active ?", ["Activer", "Ne plus afficher"]),
        _ => ("Item-Check ist aus – einschalten?", ["Einschalten", "Nicht mehr zeigen"]),
    }
}

/// PoE2 runs as administrator: its keys cannot be seen, so nothing is read (one look per key press) – said once.
pub fn admin_words(lang: &str) -> &'static str {
    match lang {
        "en" => "PoE2 runs as administrator – I can't see Ctrl+C then. Start PoE2 normally and the item check works.",
        "fr" => "PoE2 tourne en administrateur – je ne vois pas Ctrl+C. Lance PoE2 normalement et la vérif. d’objet marche.",
        _ => "PoE2 läuft als Administrator – so sehe ich Strg+C nicht. Starte PoE2 normal, dann geht der Item-Check.",
    }
}

/// A copy arrives at most this long after its key press.
pub const PRESS_MS: i64 = 2_000;

/// The clipboard is read only for a key press (Ctrl+C, or our own item key, which sends one Ctrl+C) – and once per press:
/// GGG's rule. A clipboard changed by anything else (a click, another program) is not looked at.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Copy {
    press: Option<i64>,
    held: bool,
}

impl Copy {
    /// The keys now: Ctrl and C both down (`down`; held on is one press), or a short press since the last look (`tapped`).
    pub fn keys(&mut self, down: bool, tapped: bool, now: i64) {
        if (down || tapped) && !self.held {
            self.press = Some(now);
        }
        self.held = down;
    }

    /// Our own key sent Ctrl+C at `at`.
    pub fn sent(&mut self, at: i64) {
        self.press = Some(at);
    }

    /// The clipboard changed at `now`: may it be read? (A press not older than `PRESS_MS`.)
    pub fn may_read(&self, now: i64) -> bool {
        self.press.is_some_and(|p| (0..=PRESS_MS).contains(&(now - p)))
    }

    /// Read: this press is used.
    pub fn read(&mut self) {
        self.press = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_again_once_in_the_layout_and_every_profile() {
        let mut lay = Layout { preset: "pro".into(), ..Layout::default() };
        lay.set_on(ITEM, false);
        lay.set_on("boss", false);
        lay.places.insert("quest".into(), (10, 20));
        let mut ps = Profiles { active: "campaign".into(), ..Profiles::default() };
        ps.saved.insert("endgame".into(), lay.clone());
        ps.saved.insert("stream".into(), Layout { preset: "simple".into(), ..Layout::default() });
        assert_eq!(back_on(&mut lay, &mut ps), (true, true));
        assert!(lay.is_on(ITEM) && ps.saved.values().all(|l| l.is_on(ITEM)));
        // Nothing else moves: other switches and places stay.
        assert!(!lay.is_on("boss") && lay.places["quest"] == (10, 20));
        assert_eq!(back_on(&mut lay, &mut ps), (false, false), "on already: nothing written");
        // Once: the start asks for `DONE_KEY` first and keeps it after; a new install is on anyway.
        let src = include_str!("mod.rs");
        assert!(src.contains("if setting(&dir, itemback::DONE_KEY).is_none() {") && src.contains("set_setting(itemback::DONE_KEY, \"true\");"));
    }

    #[test]
    fn the_hint_is_rare_and_gives_the_item_back() {
        let mut h = Hint::default();
        assert!(!h.copied("a", 0, false), "„Nicht mehr zeigen“");
        assert!(h.copied("a", 1_000, true) && h.shows(1_000 + HINT_SHOWN_MS - 1) && !h.shows(1_000 + HINT_SHOWN_MS));
        assert!(h.copied("b", 2_000, true), "another item while it shows: that one");
        assert_eq!(h.until, 1_000 + HINT_SHOWN_MS, "not longer for it");
        assert_eq!(h.close().as_deref(), Some("b"));
        assert!(!h.shows(2_001) && !h.copied("c", 60_000, true), "quiet for ten minutes");
        assert_eq!(h.text, None, "nothing kept");
        assert!(h.copied("c", 1_000 + HINT_GAP_MS, true) && h.copied("d", 1_000 + 2 * HINT_GAP_MS, true));
        assert!(!h.copied("e", 1_000 + 9 * HINT_GAP_MS, true), "three times in one run at most");
        for l in ["de", "en", "fr"] {
            let (t, b) = hint_words(l);
            assert!(!t.is_empty() && t.chars().count() <= 48 && b.iter().all(|x| x.chars().count() <= 18), "{l}: one line at 440 px");
        }
    }

    #[test]
    fn one_look_at_the_clipboard_per_key_press() {
        let mut c = Copy::default();
        assert!(!c.may_read(0), "changed by itself (a click, another program): not read");
        c.keys(true, false, 1_000);
        assert!(c.may_read(1_100));
        c.read();
        c.keys(true, false, 1_200);
        assert!(!c.may_read(1_250), "held on: still the same press");
        c.keys(false, false, 1_300);
        c.keys(false, true, 1_400);
        assert!(c.may_read(1_500), "a short tap between two looks");
        c.read();
        assert!(!c.may_read(1_500));
        c.keys(false, false, 2_000);
        c.keys(true, false, 3_000);
        assert!(!c.may_read(3_000 + PRESS_MS + 1), "too late: not this press's copy");
        c.sent(9_000);
        assert!(c.may_read(9_050), "our own key sends one Ctrl+C");
        // The watcher asks before every read and uses the press up.
        let src = include_str!("mod.rs");
        assert_eq!(src.matches(&["clipboard", "_text()"].concat()).count(), 2, "one place reads (and the function)");
        assert!(src.contains("copy.may_read(now)") && src.contains("copy.read();"));
    }
}
