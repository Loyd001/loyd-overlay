//! Finding Path of Exile 2's `Client.txt` and following it: only reading,
//! from where it ends, as the game appends to it. The file is opened shared
//! (Rust's default on Windows), so the game writes on undisturbed.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const GAME_DIR: &str = "Path of Exile 2";

/// Where `Client.txt` may be: Steam's libraries and the standalone client's
/// usual folders on every drive, newest first. `override_path` (from
/// `poe2-settings.json`) comes before all of them.
pub fn find(override_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = override_path.filter(|p| p.is_file()) {
        return Some(p.to_path_buf());
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    // The running game's own folder (its program's path, from Windows), then
    // Epic's install list, then Steam and the usual folders (2.1.31).
    if let Some(game) = crate::loyd::games::poe2_exe_dir() {
        if let Some(parent) = game.parent() {
            dirs.push(parent.to_path_buf());
        }
        let p = game.join("logs").join("Client.txt");
        if p.is_file() {
            return Some(p);
        }
    }
    dirs.extend(epic_dirs());
    for steam in steam_roots() {
        dirs.push(steam.join("steamapps").join("common"));
        for lib in steam_libraries(&steam) {
            dirs.push(lib.join("steamapps").join("common"));
        }
    }
    for drive in b'C'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\", drive as char));
        if !root.exists() {
            continue;
        }
        for sub in [
            "Program Files (x86)\\Grinding Gear Games",
            "Program Files\\Grinding Gear Games",
            "Grinding Gear Games",
            "Games",
            "SteamLibrary\\steamapps\\common",
            "Steam\\steamapps\\common",
        ] {
            dirs.push(root.join(sub));
        }
    }
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = dirs
        .into_iter()
        .map(|d| d.join(GAME_DIR).join("logs").join("Client.txt"))
        .filter_map(|p| {
            let modified = std::fs::metadata(&p).ok()?.modified().ok()?;
            Some((modified, p))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.dedup_by(|a, b| a.1 == b.1);
    found.into_iter().next().map(|(_, p)| p)
}

/// Epic Games: its manifests name where each game is installed.
fn epic_dirs() -> Vec<PathBuf> {
    let root = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    let dir = root.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests");
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .filter(|v| v.get("DisplayName").and_then(|d| d.as_str()).is_some_and(|d| d.to_lowercase().contains("path of exile 2")))
        .filter_map(|v| v.get("InstallLocation").and_then(|d| d.as_str()).map(PathBuf::from))
        // The manifest names the game's own folder; `find` adds "Path of Exile 2/logs".
        .filter_map(|p| p.parent().map(|x| x.to_path_buf()))
        .collect()
}

/// A folder the player picked: the game's folder, its logs folder, or the
/// file itself; Client.txt when it is there.
pub fn from_picked(picked: &Path) -> Option<PathBuf> {
    [picked.to_path_buf(), picked.join("Client.txt"), picked.join("logs").join("Client.txt"), picked.join(GAME_DIR).join("logs").join("Client.txt")]
        .into_iter()
        .find(|p| p.is_file() && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Client.txt")))
}

fn steam_roots() -> Vec<PathBuf> {
    let mut roots = vec![
        PathBuf::from("C:\\Program Files (x86)\\Steam"),
        PathBuf::from("C:\\Program Files\\Steam"),
    ];
    if let Some(pf) = std::env::var_os("ProgramFiles(x86)") {
        roots.push(PathBuf::from(pf).join("Steam"));
    }
    roots.retain(|r| r.exists());
    roots.dedup();
    roots
}

/// The library folders Steam lists in `libraryfolders.vdf` ("path" lines).
fn steam_libraries(steam: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            let rest = l.strip_prefix("\"path\"")?.trim();
            let path = rest.trim_matches('"').replace("\\\\", "\\");
            (!path.is_empty()).then(|| PathBuf::from(path))
        })
        .collect()
}

/// Follows one file from an offset, a whole line at a time.
pub struct Tail {
    pub path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
}

impl Tail {
    /// From the file's end: what was written before is history.
    pub fn at_end(path: PathBuf) -> std::io::Result<Self> {
        let offset = std::fs::metadata(&path)?.len();
        Ok(Self { path, offset, partial: Vec::new() })
    }

    /// The last `bytes` of the file before the end, as whole lines: what the
    /// overlay catches up on at start (who and where you are).
    pub fn history(&self, bytes: u64) -> Vec<String> {
        let Ok(mut f) = File::open(&self.path) else { return Vec::new() };
        let from = self.offset.saturating_sub(bytes);
        if f.seek(SeekFrom::Start(from)).is_err() {
            return Vec::new();
        }
        let mut buf = Vec::new();
        if f.take(self.offset - from).read_to_end(&mut buf).is_err() {
            return Vec::new();
        }
        let text = String::from_utf8_lossy(&buf);
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        if from > 0 && !lines.is_empty() {
            lines.remove(0); // cut mid-line
        }
        lines
    }

    /// Lines appended since the last read. A file that got shorter (cleared
    /// by the player) is followed from its new end.
    pub fn read_new(&mut self) -> std::io::Result<Vec<String>> {
        let len = std::fs::metadata(&self.path)?.len();
        if len < self.offset {
            self.offset = len;
            self.partial.clear();
            return Ok(Vec::new());
        }
        if len == self.offset {
            return Ok(Vec::new());
        }
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(self.offset))?;
        // At most 4 MB a read; the rest comes next time.
        let want = (len - self.offset).min(4 * 1024 * 1024);
        let mut buf = Vec::with_capacity(want as usize);
        f.take(want).read_to_end(&mut buf)?;
        self.offset += buf.len() as u64;
        self.partial.extend_from_slice(&buf);
        let Some(last_nl) = self.partial.iter().rposition(|&b| b == b'\n') else { return Ok(Vec::new()) };
        let whole: Vec<u8> = self.partial.drain(..=last_nl).collect();
        Ok(String::from_utf8_lossy(&whole).lines().map(|l| l.trim_end_matches('\r').to_string()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// 2.1.31: "Ordner auswählen": the game folder, its logs folder or the file.
    #[test]
    fn a_picked_folder_finds_client_txt() {
        let dir = std::env::temp_dir().join(format!("loyd-pick-{}", std::process::id()));
        let logs = dir.join("Path of Exile 2").join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("Client.txt"), "x").unwrap();
        let want = Some(logs.join("Client.txt"));
        assert_eq!(from_picked(&dir), want, "the folder above the game");
        assert_eq!(from_picked(&dir.join("Path of Exile 2")), want, "the game folder");
        assert_eq!(from_picked(&logs), want, "the logs folder");
        assert_eq!(from_picked(&logs.join("Client.txt")), want, "the file");
        assert_eq!(from_picked(&std::env::temp_dir().join("loyd-nothing-here")), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn follows_whole_lines_from_the_end() {
        let dir = std::env::temp_dir().join(format!("loyd-tail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Client.txt");
        std::fs::write(&path, "old line 1\r\nold line 2\r\n").unwrap();
        let mut t = Tail::at_end(path.clone()).unwrap();
        assert_eq!(t.history(1024), vec!["old line 1".to_string(), "old line 2".to_string()]);
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        write!(f, "new 1\r\nnew 2 half").unwrap();
        assert_eq!(t.read_new().unwrap(), vec!["new 1".to_string()]);
        write!(f, " done\r\n").unwrap();
        assert_eq!(t.read_new().unwrap(), vec!["new 2 half done".to_string()]);
        drop(f);
        std::fs::write(&path, "").unwrap();
        assert!(t.read_new().unwrap().is_empty(), "cleared: from the new end");
        std::fs::remove_dir_all(&dir).ok();
    }
}
