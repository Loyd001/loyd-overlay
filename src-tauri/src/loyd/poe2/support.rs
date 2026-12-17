//! 2.1.53: „❤️ Loyd unterstützen“ – one small line on the card after a success (an act done, the recap,
//! a piece kept with „Angelegt? Als mein Teil merken“), only in a town or the hideout, never in a fight.
//!
//! - At most twice a day, the second at least 2 hours after the first. × hides it for this moment,
//!   „Nicht mehr zeigen“ for good (`context::OFF_PREFIX` + "support").
//! - A click on an amount opens PayPal in the browser (nothing else is sent, no tracking): then no line
//!   for 30 days, and once „Danke dir! ❤️“.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use serde::{Deserialize, Serialize};

/// PayPal.me; with /2, /5, /10 a fixed amount in euros.
pub const LINK: &str = "https://paypal.me/loydtwitch";
pub const AMOUNTS: [u32; 3] = [2, 5, 10];

pub const FILE: &str = "loyd-unterstuetzen.json";
/// A success is a moment for the line this long.
pub const MOMENT_MS: i64 = 10 * 60_000;
pub const GAP_MS: i64 = 2 * 3_600_000;
pub const PER_DAY: u32 = 2;
pub const QUIET_MS: i64 = 30 * 24 * 3_600_000;

/// The link for an amount (0: without one).
pub fn link(amount: u32) -> Option<String> {
    match amount {
        0 => Some(LINK.to_string()),
        a if AMOUNTS.contains(&a) => Some(format!("{LINK}/{a}")),
        _ => None,
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Support {
    /// The day counted (local, "2026-12-15") and how often the line came that day.
    pub day: String,
    pub shown: u32,
    pub first_at: i64,
    /// The moment it shows in (a success): until when, and whether it was counted.
    pub moment_until: i64,
    pub counted: bool,
    /// × in this moment.
    pub closed: bool,
    /// A click on an amount (PayPal opened).
    pub clicked_at: Option<i64>,
    pub thanked: bool,
}

impl Support {
    /// A success just now.
    pub fn success(&mut self, now: i64) {
        if now >= self.moment_until {
            self.counted = false;
            self.closed = false;
        }
        self.moment_until = now + MOMENT_MS;
    }

    /// The line now: Some(1) the first of the day (the three amounts), Some(2) the second (one button).
    /// `calm`: in a town or the hideout; `off`: „Nicht mehr zeigen“. Counts the day when it first shows.
    pub fn due(&mut self, now: i64, day: &str, calm: bool, off: bool) -> Option<u32> {
        if off || !calm || self.closed || now >= self.moment_until {
            return None;
        }
        if self.clicked_at.is_some_and(|c| now - c < QUIET_MS) {
            return None;
        }
        if self.day != day {
            self.day = day.to_string();
            self.shown = 0;
            self.first_at = 0;
        }
        if !self.counted {
            if self.shown >= PER_DAY || (self.shown >= 1 && now - self.first_at < GAP_MS) {
                return None;
            }
            self.shown += 1;
            if self.shown == 1 {
                self.first_at = now;
            }
            self.counted = true;
        }
        Some(self.shown.min(2))
    }

    pub fn close(&mut self) {
        self.closed = true;
    }

    /// An amount clicked: quiet for 30 days, „Danke dir!“ once (`thanks`).
    pub fn clicked(&mut self, now: i64) {
        self.clicked_at = Some(now);
        self.thanked = false;
        self.closed = true;
    }

    /// „Danke dir! ❤️“ – once after a click.
    pub fn thanks(&mut self) -> bool {
        if self.clicked_at.is_some() && !self.thanked {
            self.thanked = true;
            return true;
        }
        false
    }
}

pub fn thanks_text(lang: &str) -> &'static str {
    match lang {
        "en" => "Thank you! ❤️",
        "fr" => "Merci à toi ! ❤️",
        _ => "Danke dir! ❤️",
    }
}

/// 2.1.54: one state per folder (the app has one; tests have several at the same time and write no files – a
/// single slot lost a test's state when another test swapped it in).
static NOW: parking_lot::Mutex<Vec<(std::path::PathBuf, Support)>> = parking_lot::Mutex::new(Vec::new());

/// The kept state (the app's folder), changed and written back.
pub fn with<R>(dir: &std::path::Path, f: impl FnOnce(&mut Support) -> R) -> R {
    let mut g = NOW.lock();
    let i = match g.iter().position(|(d, _)| d == dir) {
        Some(i) => i,
        None => {
            let s = std::fs::read_to_string(dir.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            g.push((dir.to_path_buf(), s));
            g.len() - 1
        }
    };
    let s = &mut g[i].1;
    let before = s.clone();
    let r = f(s);
    if *s != before && !cfg!(test) {
        if let Ok(t) = serde_json::to_string_pretty(s) {
            let _ = crate::atomic_file::write(&dir.join(FILE), t.as_bytes());
        }
    }
    r
}

/// Today, local („2026-12-15“).
pub fn today(now: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_millis_opt(now).single().map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: i64 = 3_600_000;

    #[test]
    fn twice_a_day_two_hours_apart_after_a_success_in_town() {
        let mut s = Support::default();
        assert_eq!(s.due(0, "d1", true, false), None, "no success yet");
        s.success(1_000);
        assert_eq!(s.due(2_000, "d1", false, false), None, "never in a fight");
        assert_eq!(s.due(3_000, "d1", true, false), Some(1), "text 1 with the amounts");
        assert_eq!(s.due(4_000, "d1", true, false), Some(1), "the same moment: still the first");
        assert_eq!(s.due(1_000 + MOMENT_MS, "d1", true, false), None, "the moment is over");
        // A success an hour later: not yet (2 hours after the first).
        s.success(H);
        assert_eq!(s.due(H + 1, "d1", true, false), None);
        // Two hours later: the second, text 2.
        s.success(2 * H + 5_000);
        assert_eq!(s.due(2 * H + 6_000, "d1", true, false), Some(2));
        // × : gone for this moment.
        s.close();
        assert_eq!(s.due(2 * H + 7_000, "d1", true, false), None);
        // A third success the same day: never.
        s.success(5 * H);
        assert_eq!(s.due(5 * H + 1, "d1", true, false), None, "at most twice a day");
        // The next day again.
        assert_eq!(s.due(5 * H + 2, "d2", true, false), Some(1));
        // „Nicht mehr zeigen“.
        s.success(9 * H);
        assert_eq!(s.due(9 * H + 1, "d3", true, true), None);
    }

    #[test]
    fn a_click_is_thanked_once_and_quiet_for_30_days() {
        let mut s = Support::default();
        s.success(0);
        assert_eq!(s.due(1, "d1", true, false), Some(1));
        s.clicked(2);
        assert!(s.thanks() && !s.thanks(), "„Danke dir!“ once");
        s.success(3 * H);
        assert_eq!(s.due(3 * H + 1, "d2", true, false), None);
        s.success(29 * 24 * H);
        assert_eq!(s.due(29 * 24 * H + 1, "d29", true, false), None, "30 days quiet");
        s.success(31 * 24 * H);
        assert_eq!(s.due(31 * 24 * H + 1, "d31", true, false), Some(1));
        assert_eq!(link(5).as_deref(), Some("https://paypal.me/loydtwitch/5"));
        assert_eq!(link(0).as_deref(), Some("https://paypal.me/loydtwitch"));
        assert_eq!(link(7), None, "only the three amounts");
        assert_eq!(thanks_text("de"), "Danke dir! ❤️");
    }
}
