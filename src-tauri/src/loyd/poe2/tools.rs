//! Umbau 2, Teil C: small tools of our own.
//! - Spickzettel: the player's own pictures (chosen in the main window), kept in the app's folder
//!   (`poe2-spickzettel\`), shown one at a time in an overlay, ‹ › to browse. Only png, jpg, webp, gif (by their
//!   first bytes, not the name), at most 8 MB each and 40 in all. Nothing leaves the PC.
//! - Stoppuhr: start, stop, reset – the buttons or a key of its own (none by default).
//! - The act's end against the best time: „Akt 2 geschafft · 3 Min. vor deiner Bestzeit“.
//! - The XP light: how much experience the area gives at the character's level (both from Client.txt: the level-up
//!   lines and „Generating level N area …“).
//!
//! Part of loyd-overlay. Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub const DIR: &str = "poe2-spickzettel";
pub const MAX_FILES: usize = 40;
pub const MAX_BYTES: usize = 8 * 1024 * 1024;

/// The picture's kind by its first bytes (the name does not count).
pub fn kind(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if b.starts_with(b"GIF8") {
        Some("gif")
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

pub fn mime(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        _ => "image/webp",
    }
}

/// Only names this app gave: digits, a dot, a known kind.
pub fn valid_name(n: &str) -> bool {
    match n.split_once('.') {
        Some((stem, ext)) => !stem.is_empty() && stem.len() <= 20 && stem.bytes().all(|c| c.is_ascii_digit()) && ["png", "jpg", "gif", "webp"].contains(&ext),
        None => false,
    }
}

pub fn folder(app_dir: &Path) -> PathBuf {
    app_dir.join(DIR)
}

/// The pictures in the order they were added.
pub fn list(app_dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(folder(app_dir))
        .map(|r| r.flatten().filter_map(|e| e.file_name().to_str().map(str::to_string)).filter(|n| valid_name(n)).collect())
        .unwrap_or_default();
    out.sort();
    out
}

/// A picture added: its new name, or why not ("kind", "size", "full", "write").
pub fn add(app_dir: &Path, bytes: &[u8], now_ms: i64) -> Result<String, &'static str> {
    let ext = kind(bytes).ok_or("kind")?;
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err("size");
    }
    if list(app_dir).len() >= MAX_FILES {
        return Err("full");
    }
    let dir = folder(app_dir);
    std::fs::create_dir_all(&dir).map_err(|_| "write")?;
    let mut n = now_ms.max(0);
    let name = loop {
        let name = format!("{n:013}.{ext}");
        if !dir.join(&name).exists() {
            break name;
        }
        n += 1;
    };
    crate::atomic_file::write(&dir.join(&name), bytes).map_err(|_| "write")?;
    Ok(name)
}

pub fn remove(app_dir: &Path, name: &str) -> bool {
    valid_name(name) && std::fs::remove_file(folder(app_dir).join(name)).is_ok()
}

pub fn read(app_dir: &Path, name: &str) -> Option<(Vec<u8>, &'static str)> {
    if !valid_name(name) {
        return None;
    }
    let bytes = std::fs::read(folder(app_dir).join(name)).ok()?;
    let k = kind(&bytes)?;
    Some((bytes, mime(k)))
}

/// The stopwatch: running since (ms), and the time before that.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Watch {
    pub since: Option<i64>,
    pub acc: i64,
}

impl Watch {
    pub fn toggle(&mut self, now: i64) {
        match self.since.take() {
            Some(t) => self.acc += (now - t).max(0),
            None => self.since = Some(now),
        }
    }
    pub fn reset(&mut self) {
        *self = Watch::default();
    }
    pub fn ms(&self, now: i64) -> i64 {
        self.acc + self.since.map_or(0, |t| (now - t).max(0))
    }
    pub fn json(&self, now: i64) -> Value {
        json!({ "running": self.since.is_some(), "ms": self.ms(now) })
    }
}

/// The act's end against the best time before it (`diff` = this run − best, ms). Ich-Form not needed: the player's time.
pub fn best_line(lang: &str, act: u32, diff: i64) -> String {
    let a = diff.abs();
    let amount = if a >= 60_000 {
        let m = (a as f64 / 60_000.0).round() as i64;
        match lang {
            "en" => format!("{m} min"),
            "fr" => format!("{m} min"),
            _ => format!("{m} Min."),
        }
    } else {
        let s = (a / 1000).max(1);
        match lang {
            "en" => format!("{s} s"),
            "fr" => format!("{s} s"),
            _ => format!("{s} Sek."),
        }
    };
    let even = a < 5_000;
    match (lang, even, diff < 0) {
        ("en", true, _) => format!("⏱ Act {act} done · level with your best time"),
        ("en", false, true) => format!("⏱ Act {act} done · {amount} ahead of your best time"),
        ("en", false, false) => format!("⏱ Act {act} done · {amount} behind your best time"),
        ("fr", true, _) => format!("⏱ Acte {act} fini · à égalité avec ton record"),
        ("fr", false, true) => format!("⏱ Acte {act} fini · {amount} d’avance sur ton record"),
        ("fr", false, false) => format!("⏱ Acte {act} fini · {amount} de retard sur ton record"),
        (_, true, _) => format!("⏱ Akt {act} geschafft · gleichauf mit deiner Bestzeit"),
        (_, false, true) => format!("⏱ Akt {act} geschafft · {amount} vor deiner Bestzeit"),
        (_, false, false) => format!("⏱ Akt {act} geschafft · {amount} hinter deiner Bestzeit"),
    }
}

/// The XP light: the share of experience the area gives at this level (1.0 = all). The rule known from the game:
/// a safe range of 3 + level/16 levels; beyond it the experience shrinks ((L+5)/(L+5+d^2.5))^1.5. An estimate –
/// the game's own number may differ a little; never from the game's memory, only from the two levels in Client.txt.
pub fn xp_share(level: u32, area: u32) -> f64 {
    if level == 0 || area == 0 {
        return 1.0;
    }
    let safe = 3 + level / 16;
    let d = (level as i64 - area as i64).unsigned_abs() as u32;
    let eff = d.saturating_sub(safe) as f64;
    if eff == 0.0 {
        return 1.0;
    }
    let l = level as f64;
    ((l + 5.0) / (l + 5.0 + eff.powf(2.5))).powf(1.5).clamp(0.01, 1.0)
}

/// For the XP overlay: level, area level (when the log said it), the share, and whether too high or too low.
/// Umbau 2 (Loyd, 19.12.: „Ardura-Karawane: Gebiet 32 bei Stufe 28“ – the game itself writes `Generating level 32 area
/// "G2_town"`): in a town or hideout no XP is won, so the light says „Stadt“, no level and no share.
pub fn xp_json(level: u32, area: Option<u32>, town: bool) -> Value {
    if town {
        return json!({ "level": level, "area": Value::Null, "town": true });
    }
    match area.filter(|a| *a > 0) {
        Some(a) if level > 0 => {
            let share = xp_share(level, a);
            let side = if share >= 0.999 { "ok" } else if level > a { "high" } else { "low" };
            json!({ "level": level, "area": a, "pct": (share * 100.0).round() as u32, "side": side, "safe": 3 + level / 16 })
        }
        _ => json!({ "level": level, "area": Value::Null }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("loyd-tools-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Spickzettel: only real pictures (by their bytes), kept in the app's folder, listed in order, removed again;
    /// names from outside never read.
    #[test]
    fn cheat_sheet_pictures() {
        let d = tmp("cheat");
        let png = [0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0];
        assert_eq!(add(&d, b"<script>", 1), Err("kind"));
        let a = add(&d, &png, 1_000).unwrap();
        let b = add(&d, &png, 1_000).unwrap();
        assert_ne!(a, b, "the same moment twice: two names");
        assert_eq!(list(&d), vec![a.clone(), b.clone()]);
        assert_eq!(read(&d, &a).map(|(_, m)| m), Some("image/png"));
        assert!(read(&d, "../secret.png").is_none() && read(&d, "x.exe").is_none() && !valid_name("1.png.exe"));
        assert!(remove(&d, &a) && list(&d) == vec![b]);
        assert_eq!(kind(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn stopwatch() {
        let mut w = Watch::default();
        w.toggle(1_000);
        assert_eq!(w.ms(4_000), 3_000);
        w.toggle(5_000);
        assert_eq!((w.ms(9_000), w.json(9_000)["running"].as_bool()), (4_000, Some(false)), "stopped: stays");
        w.toggle(10_000);
        assert_eq!(w.ms(11_000), 5_000, "on again: adds up");
        w.reset();
        assert_eq!(w.ms(20_000), 0);
    }

    /// Loyd: „Du bist X Minuten vor/hinter deiner Bestzeit“ at the act's end, in three languages.
    #[test]
    fn act_end_against_the_best() {
        assert_eq!(best_line("de", 2, -180_000), "⏱ Akt 2 geschafft · 3 Min. vor deiner Bestzeit");
        assert_eq!(best_line("de", 3, 125_000), "⏱ Akt 3 geschafft · 2 Min. hinter deiner Bestzeit");
        assert_eq!(best_line("de", 1, 40_000), "⏱ Akt 1 geschafft · 40 Sek. hinter deiner Bestzeit");
        assert!(best_line("de", 1, 2_000).contains("gleichauf"));
        assert!(best_line("en", 2, -60_000).contains("1 min ahead"));
        assert!(best_line("fr", 2, 60_000).contains("1 min de retard"));
    }

    /// The XP light: full inside the safe range, less outside, from the two levels only.
    #[test]
    fn xp_light() {
        assert_eq!(xp_share(28, 30), 1.0, "2 under: safe (3 + 28/16 = 4)");
        assert_eq!(xp_share(28, 32), 1.0, "4: still safe");
        // 8 levels off at 28: 4 beyond the safe range – about a third of the experience ((33/(33+32))^1.5 ≈ 0.36).
        assert!((xp_share(28, 36) - 0.36).abs() < 0.01, "{}", xp_share(28, 36));
        assert!(xp_share(28, 18) < xp_share(28, 23), "further off: less");
        let j = xp_json(28, Some(40), false);
        assert_eq!(j["side"], "low");
        assert_eq!(xp_json(40, Some(28), false)["side"], "high");
        assert_eq!(xp_json(28, Some(30), false)["pct"], 100);
        assert!(xp_json(28, None, false)["area"].is_null(), "no area level in the log: none shown");
        // Loyd's Client.txt: „Generating level 32 area "G2_town"“ at level 28 – a town: „Stadt“, no share.
        let t = xp_json(28, Some(32), true);
        assert_eq!(t["town"], true);
        assert!(t["area"].is_null() && t.get("pct").is_none(), "{t}");
    }
}
