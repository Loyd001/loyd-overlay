//! Tests only (2.1.50, NACHTEST 6): every symbol the app shows is one Windows 10 draws.
//! Loyd saw an empty box before "Verkaufen" – the coin emoji (Emoji 13.0, 2020) is not in Windows 10's
//! emoji font. Every emoji and symbol in our pages, scripts, texts and Rust strings is
//! checked against SAFE; a new one is added there only after checking it is Emoji 12.0
//! or older (Windows 10 1903+) or in Segoe UI Symbol.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::Path;

/// Shown on Windows 10 (Segoe UI Emoji up to Emoji 12.0, Segoe UI Symbol).
const SAFE: &str = "©ℹ←→↔↗↺↻−∞≈≤⌨⏱⏳⏸ⓘ■▲▴▶▸▼▾○●☃★☐☑☠⚔⚙⚠⚡⚪✂✅✓✕✗✨❓❤➕➜⠿⬆⭐⭕\
🆕🌀🌐🌳🎁🎉🎒🎣🎨🎮🎯🏆🏰🐞👀👉👍👎👑👟👢👻💀💍💎💡💥💬💰💾📁📂📈📊📋📌📍📏📖📝📢📤📦📬📱📷📺\
🔄🔌🔍🔎🔔🔢🔤🔥🔧🔱🔴🔹🖥🖱🖼🗡🗺😀😅😐🚀🛒🛠🛡🟡🟢🧙🧠🧩🧭🧹🩺";

/// Emoji 13.0 and later (2020+): an empty box on Windows 10.
fn too_new(c: char) -> bool {
    let u = c as u32;
    matches!(u,
        0x1FA74 | 0x1FA83..=0x1FAFF | 0x1F6D6..=0x1F6DF | 0x1F6FB..=0x1F6FF | 0x1F90C | 0x1F972
        | 0x1F977..=0x1F978 | 0x1F9A3..=0x1F9A4 | 0x1F9AB..=0x1F9AD | 0x1F9CB..=0x1F9CC | 0x1F7F0 | 0x1F979)
}

/// A symbol worth checking: emoji and pictographs, arrows, shapes, dingbats, braille.
fn symbol(c: char) -> bool {
    let u = c as u32;
    (0x1F000..=0x1FAFF).contains(&u) || (0x2190..=0x2BFF).contains(&u) || (0x2460..=0x24FF).contains(&u) || u == 0xA9 || u == 0x2139
}

fn files() -> Vec<std::path::PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    let mut add = |dir: &str, ok: &dyn Fn(&str) -> bool| {
        for e in std::fs::read_dir(root.join(dir)).unwrap_or_else(|_| panic!("{dir}")).flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if ok(&n) {
                out.push(e.path());
            }
        }
    };
    let code = |n: &str| n.ends_with(".rs") || n.ends_with(".html") || n.ends_with(".js");
    add("src-tauri/src/loyd", &code);
    add("src-tauri/src/loyd/poe2", &code);
    add("public/src/js", &|n| n.starts_with("loyd") && n.ends_with(".js"));
    add("src/data/i18n/loyd", &|n| n.ends_with(".json"));
    for f in ["src/data/features.json", "src/loyd/release-notes.json"] {
        out.push(root.join(f));
    }
    out
}

#[test]
fn every_symbol_is_one_windows_draws() {
    for c in SAFE.chars() {
        assert!(!too_new(c), "{c} (U+{:X}) is in SAFE but too new for Windows 10", c as u32);
    }
    let mut checked = 0;
    let mut wrong = Vec::new();
    for f in files() {
        let text = std::fs::read_to_string(&f).unwrap_or_else(|_| panic!("{}", f.display()));
        checked += 1;
        for (n, line) in text.lines().enumerate() {
            for c in line.chars().filter(|c| symbol(*c) && !SAFE.contains(*c)) {
                wrong.push(format!("{}:{} {c} (U+{:X})", f.file_name().unwrap().to_string_lossy(), n + 1, c as u32));
            }
        }
    }
    assert!(checked > 40, "the files were found ({checked})");
    assert!(wrong.is_empty(), "symbols not on the safe list:\n{}", wrong.join("\n"));
}

#[test]
fn the_check_sees_the_coin() {
    assert!(too_new('\u{1FA99}'), "the coin (Emoji 13.0)");
    assert!(too_new('\u{1FA9F}') && too_new('\u{1F6DF}'), "window, ring buoy");
    assert!(!too_new('💰') && !too_new('🧹') && !too_new('🩺') && !too_new('🟢'));
    assert!(symbol('\u{1FA99}') && !SAFE.contains('\u{1FA99}'));
    assert!(!symbol('ä') && !symbol('–'));
}
