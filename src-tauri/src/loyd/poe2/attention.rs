//! 2.1.47: notes over the game that must never come in a fight – "🔴 Loyd ist jetzt live" and
//! "📬 Antwort von loyd.gg". Shown only in a safe moment (in a town or hideout, or right after an
//! area change, both from Client.txt), short (6–10 s, no endless animation), clickable, with ×.
//!
//! Live (Loyd: "bei allen, die die App offen haben"): once per stream and app session – when he goes
//! live while you play, at the next safe moment; when you start playing while he is live, 2–3 minutes
//! after your first area. Never while he is offline. "Live-Hinweis: groß / klein / aus" (klein: only the
//! line in the build box). The live state is the one the app already asks (live.rs, every 2 minutes).
//!
//! 2.1.48 (Loyd): "⬆️ Update X ist da – [Jetzt] [Später]" – once per version, in a safe moment, 8 s,
//! with ×. [Jetzt] installs at once (the overlay restarts, the game keeps running), [Später] leaves it
//! for the game's end (the card's note stays). The Store package: "Update im Microsoft Store holen"
//! opens the Store page. The update itself is found by update.rs (`update::announce`).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

/// Settings: "gross" (default), "klein", "aus".
pub const LIVE_NOTE_KEY: &str = "loyd.poe2.liveNote";
pub const LIVE_MODES: [&str; 3] = ["gross", "klein", "aus"];
/// After an area change this long counts as safe (the loading screen, the start of the area).
pub const SAFE_AFTER_AREA_MS: i64 = 20_000;
/// Started playing while he is live: this long after the first area.
pub const LIVE_WAIT_MS: i64 = 150_000;
pub const LIVE_SHOWN_MS: i64 = 6_000;
pub const REPLY_SHOWN_MS: i64 = 10_000;
/// 2.1.48: the update note.
pub const UPDATE_SHOWN_MS: i64 = 8_000;
/// 2.1.48: the version told about (ours, so a restart does not tell it again).
pub const UPDATE_TOLD_KEY: &str = "loyd.poe2.updateNoteTold";
/// 2.1.48: Settings → "Update-Hinweis zeigen (Beispiel)": a new value each press.
pub const UPDATE_TEST_KEY: &str = "loyd.updateTest";

#[derive(Debug, Default, Clone)]
pub struct Attention {
    /// Told for this stream (reset when he goes offline).
    pub live_told: bool,
    /// The first area of this app session, the last area change.
    pub first_area_at: Option<i64>,
    pub last_area_at: i64,
    /// The report answer told about (its number).
    pub reply_told: Option<String>,
    /// 2.1.48: the example button's value seen last (None: not looked yet), and an example waiting.
    pub update_test_seen: Option<Option<String>>,
    pub update_example: bool,
}

impl Attention {
    pub fn area(&mut self, now: i64) {
        self.first_area_at.get_or_insert(now);
        self.last_area_at = now;
    }

    /// In a town or hideout, or just after an area change.
    pub fn safe(&self, in_town: bool, now: i64) -> bool {
        self.first_area_at.is_some() && (in_town || now - self.last_area_at <= SAFE_AFTER_AREA_MS)
    }

    /// The big live note now? `test`: the settings' example (no waiting after the first area).
    pub fn live_due(&mut self, live: bool, test: bool, mode: &str, in_town: bool, now: i64) -> bool {
        if !live {
            self.live_told = false;
            return false;
        }
        let waited = test || self.first_area_at.is_some_and(|f| now >= f + LIVE_WAIT_MS);
        if mode == "gross" && !self.live_told && waited && self.safe(in_town, now) {
            self.live_told = true;
            return true;
        }
        false
    }

    /// 2.1.50 (NACHTEST 10): `live` as known – None: not known now (no net, loyd.gg not reached). The big
    /// note waits for the next safe moment however long that takes (40 minutes, an hour); only a known
    /// "not live any more" drops it. Not knowing for a moment never drops it, nor tells it twice.
    pub fn live_due_known(&mut self, live: Option<bool>, test: bool, mode: &str, in_town: bool, now: i64) -> bool {
        match live {
            None => false,
            Some(l) => self.live_due(l, test, mode, in_town, now),
        }
    }

    /// 2.1.48: the update note now? Once per version (`told`: the one told about), in a safe moment.
    pub fn update_due(&self, found: Option<&str>, told: Option<&str>, in_town: bool, now: i64) -> bool {
        found.is_some_and(|v| told != Some(v)) && self.safe(in_town, now)
    }

    /// 2.1.48: the example button pressed (a new value; the first look only notes it).
    pub fn update_test(&mut self, value: Option<String>) {
        match &self.update_test_seen {
            None => self.update_test_seen = Some(value),
            Some(seen) if *seen != value => {
                self.update_test_seen = Some(value);
                self.update_example = true;
            }
            _ => {}
        }
    }

    /// The answer to a report, once, in a safe moment.
    pub fn reply_due(&mut self, nr: Option<&str>, in_town: bool, now: i64) -> bool {
        match nr {
            Some(n) if self.reply_told.as_deref() != Some(n) && self.safe(in_town, now) => {
                self.reply_told = Some(n.to_string());
                true
            }
            _ => false,
        }
    }
}

/// The live note's words.
pub fn live_text(lang: &str) -> &'static str {
    match lang {
        "en" => "🔴 Loyd is live now – twitch.tv/loyd",
        "fr" => "🔴 Loyd est en live – twitch.tv/loyd",
        _ => "🔴 Loyd ist jetzt live – twitch.tv/loyd",
    }
}

/// 2.1.48: the update note's words.
pub fn update_text(version: &str, example: bool, lang: &str) -> String {
    let ex = if example { match lang { "en" => " (example)", "fr" => " (exemple)", _ => " (Beispiel)" } } else { "" };
    match lang {
        "en" => format!("⬆️ Update {version} is here{ex}"),
        "fr" => format!("⬆️ Mise à jour {version} disponible{ex}"),
        _ => format!("⬆️ Update {version} ist da{ex}"),
    }
}

/// 2.1.48: its buttons: [now, later]; the Store package's goes to the Store.
pub fn update_buttons(store: bool, lang: &str) -> [&'static str; 2] {
    match (lang, store) {
        ("en", false) => ["Now", "Later"],
        ("en", true) => ["Get the update in the Microsoft Store", "Later"],
        ("fr", false) => ["Maintenant", "Plus tard"],
        ("fr", true) => ["Obtenir la mise à jour dans le Microsoft Store", "Plus tard"],
        (_, false) => ["Jetzt", "Später"],
        (_, true) => ["Update im Microsoft Store holen", "Später"],
    }
}

/// The answer's note: "📬 Antwort von loyd.gg: …" (short; the whole answer stays on the card).
/// 2.1.50 (Loyd): always "📬 Antwort von Loyd: …"; "Behoben ✅" only when marked done in the admin.
pub fn reply_text(answer: &str, fixed: bool, lang: &str) -> String {
    let (head, done, none) = match lang {
        "en" => ("📬 Reply from Loyd", "Fixed ✅", "your report"),
        "fr" => ("📬 Réponse de Loyd", "Corrigé ✅", "ton signalement"),
        _ => ("📬 Antwort von Loyd", "Behoben ✅", "deine Meldung"),
    };
    let a: String = answer.trim().chars().take(160).collect();
    let more = if answer.trim().chars().count() > 160 { "…" } else { "" };
    match (a.is_empty(), fixed) {
        (true, true) => format!("{head}: {none} – {done}"),
        (true, false) => head.to_string(),
        (false, true) => format!("{head}: {a}{more} · {done}"),
        (false, false) => format!("{head}: {a}{more}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_once_per_stream_and_only_when_safe() {
        let mut a = Attention::default();
        // Not playing yet: nothing (no area seen).
        assert!(!a.live_due(true, false, "gross", true, 1_000));
        // Started playing while he is live: not before 2.5 minutes, and only when safe.
        a.area(10_000);
        assert!(!a.live_due(true, false, "gross", true, 20_000), "too early");
        assert!(!a.live_due(true, false, "gross", false, 10_000 + LIVE_WAIT_MS + 30_000), "in a fight area, long after the change");
        assert!(a.live_due(true, false, "gross", true, 10_000 + LIVE_WAIT_MS + 30_000), "in town");
        assert!(!a.live_due(true, false, "gross", true, 10_000 + LIVE_WAIT_MS + 60_000), "once per stream");
        // Offline, then live again (a new stream): once more, right after an area change.
        assert!(!a.live_due(false, false, "gross", true, 900_000));
        a.area(1_000_000);
        assert!(a.live_due(true, false, "gross", false, 1_005_000), "just after an area change");
        // "klein" and "aus": never the big note.
        let mut b = Attention::default();
        b.area(0);
        assert!(!b.live_due(true, false, "klein", true, 999_999) && !b.live_due(true, false, "aus", true, 999_999));
        // The example: no waiting after the first area, but still only when safe.
        let mut c = Attention::default();
        c.area(0);
        assert!(!c.live_due(true, true, "gross", false, 60_000));
        assert!(c.live_due(true, true, "gross", true, 60_000));
    }

    /// 2.1.50 (NACHTEST 10): the live note waits without end for a safe moment; offline: dropped.
    #[test]
    fn the_live_note_waits_for_a_safe_moment() {
        let min = 60_000;
        let mut a = Attention::default();
        a.area(0);
        // He goes live; you are in a fight area for 45 minutes – asked every second, nothing yet.
        for t in (LIVE_WAIT_MS..45 * min).step_by(1_000) {
            assert!(!a.live_due_known(Some(true), false, "gross", false, t), "{t}: not in a fight");
            // loyd.gg not reached for a moment: still waiting, not dropped.
            if t % (7 * min) == 0 {
                assert!(!a.live_due_known(None, false, "gross", true, t));
            }
        }
        assert!(!a.live_told, "still waiting after 45 minutes");
        // The next town: now – and only once.
        assert!(a.live_due_known(Some(true), false, "gross", true, 45 * min));
        assert!(!a.live_due_known(Some(true), false, "gross", true, 46 * min));
        assert!(!a.live_due_known(None, false, "gross", true, 47 * min) && !a.live_due_known(Some(true), false, "gross", true, 48 * min), "not twice after not knowing");
        // Live while you fight, but offline before the next safe moment: dropped, never shown.
        let mut b = Attention::default();
        b.area(0);
        assert!(!b.live_due_known(Some(true), false, "gross", false, 40 * min));
        assert!(!b.live_due_known(Some(false), false, "gross", false, 50 * min));
        assert!(!b.live_due_known(Some(false), false, "gross", true, 55 * min), "in town, but he is offline");
        b.area(60 * min);
        assert!(!b.live_due_known(Some(false), false, "gross", false, 60 * min + 1_000));
    }

    #[test]
    fn a_reply_once_when_safe() {
        let mut a = Attention::default();
        a.area(0);
        assert!(!a.reply_due(Some("abc"), false, 60_000), "not in a fight");
        assert!(a.reply_due(Some("abc"), true, 60_000));
        assert!(!a.reply_due(Some("abc"), true, 70_000), "once");
        assert!(!a.reply_due(None, true, 80_000));
        // 2.1.50: "Antwort von Loyd"; "Behoben ✅" only when marked done in the admin.
        assert_eq!(reply_text("Test zurück", false, "de"), "📬 Antwort von Loyd: Test zurück");
        assert_eq!(reply_text("Ist drin", true, "de"), "📬 Antwort von Loyd: Ist drin · Behoben ✅");
        assert_eq!(reply_text("", true, "en"), "📬 Reply from Loyd: your report – Fixed ✅");
        assert!(reply_text(&"x".repeat(300), false, "en").ends_with('…'));
        assert_eq!(live_text("fr"), "🔴 Loyd est en live – twitch.tv/loyd");
    }

    #[test]
    fn the_update_note_once_per_version_when_safe() {
        let mut a = Attention::default();
        assert!(!a.update_due(Some("2.1.49"), None, true, 1_000), "not playing yet");
        a.area(0);
        assert!(!a.update_due(Some("2.1.49"), None, false, 60_000), "never in a fight");
        assert!(a.update_due(Some("2.1.49"), None, true, 60_000), "in town");
        assert!(a.update_due(Some("2.1.49"), None, false, 10_000), "just after an area change");
        assert!(!a.update_due(Some("2.1.49"), Some("2.1.49"), true, 60_000), "told already");
        assert!(a.update_due(Some("2.1.50"), Some("2.1.49"), true, 60_000), "a newer one: once more");
        assert!(!a.update_due(None, None, true, 60_000));
        // The example button: the first look only notes the value; each press after it shows one.
        a.update_test(Some("1".into()));
        assert!(!a.update_example);
        a.update_test(Some("1".into()));
        assert!(!a.update_example);
        a.update_test(Some("2".into()));
        assert!(a.update_example);
        assert_eq!(update_text("2.1.49", false, "de"), "⬆️ Update 2.1.49 ist da");
        assert_eq!(update_text("2.1.49", true, "en"), "⬆️ Update 2.1.49 is here (example)");
        assert_eq!(update_buttons(false, "de"), ["Jetzt", "Später"]);
        assert_eq!(update_buttons(true, "de")[0], "Update im Microsoft Store holen");
    }
}
