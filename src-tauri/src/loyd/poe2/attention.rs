//! 2.1.47: notes over the game that must never come in a fight – "🔴 Loyd ist jetzt live" and
//! "📬 Antwort von loyd.gg". Shown only in a safe moment (in a town or hideout, or right after an
//! area change, both from Client.txt), short (6–10 s, no endless animation), clickable, with ×.
//!
//! Live (Loyd: "bei allen, die die App offen haben"): once per stream and app session – when he goes
//! live while you play, at the next safe moment; when you start playing while he is live, 2–3 minutes
//! after your first area. Never while he is offline. "Live-Hinweis: groß / klein / aus" (klein: only the
//! line in the build box). The live state is the one the app already asks (live.rs, every 2 minutes).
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

#[derive(Debug, Default, Clone)]
pub struct Attention {
    /// Told for this stream (reset when he goes offline).
    pub live_told: bool,
    /// The first area of this app session, the last area change.
    pub first_area_at: Option<i64>,
    pub last_area_at: i64,
    /// The report answer told about (its number).
    pub reply_told: Option<String>,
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

/// The answer's note: "📬 Antwort von loyd.gg: …" (short; the whole answer stays on the card).
pub fn reply_text(answer: &str, lang: &str) -> String {
    let head = match lang {
        "en" => "📬 Reply from loyd.gg",
        "fr" => "📬 Réponse de loyd.gg",
        _ => "📬 Antwort von loyd.gg",
    };
    let a: String = answer.trim().chars().take(160).collect();
    if a.is_empty() {
        return head.to_string();
    }
    let more = if answer.trim().chars().count() > 160 { "…" } else { "" };
    format!("{head}: {a}{more}")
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

    #[test]
    fn a_reply_once_when_safe() {
        let mut a = Attention::default();
        a.area(0);
        assert!(!a.reply_due(Some("abc"), false, 60_000), "not in a fight");
        assert!(a.reply_due(Some("abc"), true, 60_000));
        assert!(!a.reply_due(Some("abc"), true, 70_000), "once");
        assert!(!a.reply_due(None, true, 80_000));
        assert!(reply_text("Ist behoben, danke!", "de") == "📬 Antwort von loyd.gg: Ist behoben, danke!");
        assert!(reply_text(&"x".repeat(300), "en").ends_with('…'));
        assert_eq!(live_text("fr"), "🔴 Loyd est en live – twitch.tv/loyd");
    }
}
