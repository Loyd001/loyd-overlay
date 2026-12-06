//! The progress picture to share ("Akt 3 geschafft", 1080×1920, own design,
//! drawn on the page): saved as PNG under Pictures\loyd.gg. The page copies
//! it to the clipboard itself. Nothing is uploaded.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::{Path, PathBuf};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// 2.1.36: where shared pictures go (Pictures\loyd.gg), for "Ordner öffnen".
pub fn share_dir() -> Option<PathBuf> {
    pictures().map(|p| p.join("loyd.gg"))
}

/// 2.1.36: where the recaps go (Dokumente\loyd.gg\Rückblicke).
pub fn recap_dir() -> Option<PathBuf> {
    crate::loyd::own_documents_dir().map(|d| d.join("loyd.gg").join("Rückblicke"))
}

/// Save `png` as `<name>-<date>.png` in Pictures\loyd.gg.
pub fn save_png(png: &[u8], name: &str) -> Result<PathBuf, String> {
    let dir = share_dir().ok_or("no Pictures folder")?;
    save_in(&dir, png, name, &chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string())
}

/// A session recap's picture: Dokumente\loyd.gg\Rückblicke, the last 20 kept.
pub fn save_recap(png: &[u8]) -> Result<PathBuf, String> {
    let dir = recap_dir().ok_or("no Documents folder")?;
    let path = save_in(&dir, png, "rueckblick", &chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string())?;
    let mut all: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "png")).collect();
    all.sort();
    for old in all.iter().take(all.len().saturating_sub(20)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(path)
}

fn save_in(dir: &Path, png: &[u8], name: &str, stamp: &str) -> Result<PathBuf, String> {
    if !png.starts_with(PNG) {
        return Err("not a PNG".into());
    }
    let clean: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_ascii_lowercase() } else { '-' })
        .take(40)
        .collect();
    let clean = if clean.trim_matches('-').is_empty() { "loyd-poe2".to_string() } else { clean };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Two pictures in the same second (TikTok, then Discord): both kept.
    let mut path = dir.join(format!("{clean}-{stamp}.png"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{clean}-{stamp}-{n}.png"));
        n += 1;
    }
    std::fs::write(&path, png).map_err(|e| e.to_string())?;
    Ok(path)
}

/// The user's Pictures folder (where Windows has it, also when moved).
#[cfg(windows)]
fn pictures() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

#[cfg(not(windows))]
fn pictures() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Pictures"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_only_a_png_under_a_clean_name() {
        let dir = std::env::temp_dir().join(format!("loyd-share-{}", std::process::id()));
        let png = [PNG, b"rest"].concat();
        let p = save_in(&dir, &png, "Akt 3/../geschafft", "2026-12-04-120000").unwrap();
        assert_eq!(p.file_name().unwrap().to_str(), Some("akt-3----geschafft-2026-12-04-120000.png"));
        assert_eq!(p.parent(), Some(dir.as_path()), "no way out of the folder");
        assert!(save_in(&dir, b"<html>", "x", "s").is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
