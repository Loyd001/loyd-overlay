//! Safety copies of what the overlay keeps for the player (TEST-7: an
//! uninstall with "Anwendungsdaten löschen" took progress, times, the name
//! memory, character sheets, window places and settings, and nothing could
//! bring them back).
//!
//! - Where: `Dokumente\loyd.gg\Sicherung\<Datum_Uhrzeit>\`, outside the app's
//!   folder (an uninstall never touches it). The last `KEEP` copies stay.
//! - When: at the start, every 2 hours when something changed (`EVERY_MS`), and before an update is
//!   installed. Nothing changed since the newest copy: no new one.
//! - What: the player's own files (`OWN`), only when they read as JSON (a
//!   broken file is never copied over a good copy). Not: what loyd.gg sends
//!   anew (route, bosses, glossary), logs, the account token, the fight
//!   history (large, and it holds other players' names: Dokumente is often
//!   synced to a cloud). `settings.json` without its secrets
//!   (`is_secret`).
//! - Back: at the start, before anything reads the files. The folder lost
//!   all of them (uninstalled with the data, deleted): everything from the
//!   newest copy. A single file broken (not JSON): that one, from the newest
//!   copy where it reads. Then once "Deine Daten wurden wiederhergestellt".
//!
//! A copy is complete only with its `sicherung.json` (written last, into a
//! temporary folder that is then renamed): a half-written copy is never used.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// How many copies stay.
/// 2.1.47: 12 (copies come every 2 hours now, not once a day).
pub const KEEP: usize = 12;
/// A copy at least this often while the overlay runs.
/// 2.1.47 (Store ↔ GitHub version: the Store package keeps its own AppData, Dokumente is the same for
/// both – the other one brings the data back from here at its first start): every 2 hours when
/// something changed (unchanged: no new copy), so a switch loses at most that.
pub const EVERY_MS: i64 = 2 * 3600 * 1000;
const MANIFEST: &str = "sicherung.json";
const FORMAT: &str = "loyd-sicherung";

/// The player's own files in the app's folder.
pub const OWN: [&str; 24] = [
    "poe2-recaps.json",
    "poe2-build.json",
    // 2.4.0: the player's own builds.
    "poe2-own-builds.json",
    "loyd-guide.json",
    "settings.json",
    "character_sheets.json",
    "personal_bests.json",
    "entry_ledger.json",
    "loyd-memory.json",
    "poe2-run.json",
    "poe2-best.json",
    "poe2-progress.json",
    "poe2-times.json",
    "poe2-window.json",
    "start-window.json",
    "poe2-scale.json",
    "poe2-settings.json",
    "poe2-areas.json",
    "poe2-route-fields.json",
    "poe2-bosses-fields.json",
    // 2.1.26: "Das trage ich" and the rewards already told about.
    "poe2-worn.json",
    "poe2-told.json",
    // 2.1.27: the tree's and the buyers' windows, where they were put.
    "poe2-tree-window.json",
    "poe2-trade-window.json",
];

/// `Dokumente\loyd.gg\Sicherung`.
pub fn default_root() -> Option<PathBuf> {
    crate::loyd::own_documents_dir().map(|d| d.join("loyd.gg").join("Sicherung"))
}

/// A settings key that holds a secret: never in a safety copy, never shown in the settings window.
pub(crate) fn is_secret(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    ["overlaykey", "streamerkey", "token", "secret", "password"].iter().any(|w| k.contains(w))
}

/// A file's bytes when it reads as JSON (settings without secrets).
fn good(path: &Path, name: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    let mut v: Value = serde_json::from_slice(&bytes).ok()?;
    if name == "settings.json" {
        let m = v.as_object_mut()?;
        m.retain(|k, _| !is_secret(k));
        return serde_json::to_vec_pretty(&v).ok();
    }
    Some(bytes)
}

/// The copies, newest first (complete ones only).
pub fn copies(root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) && p.join(MANIFEST).is_file())
        .collect();
    out.sort();
    out.reverse();
    out
}

/// 2.3.1 (oldticks.rs): one file as each complete copy has it, with the copy's time – the oldest first.
pub fn file_over_time(root: &Path, name: &str) -> Vec<(i64, Option<String>)> {
    let mut out: Vec<(i64, Option<String>)> = copies(root)
        .into_iter()
        .filter_map(|c| {
            let at = serde_json::from_slice::<Value>(&std::fs::read(c.join(MANIFEST)).ok()?).ok()?.get("zeit")?.as_i64()?;
            Some((at, std::fs::read_to_string(c.join(name)).ok()))
        })
        .collect();
    out.sort_by_key(|c| c.0);
    out
}

/// The files of a copy: name → bytes.
fn files_of(copy: &Path) -> Vec<(String, Vec<u8>)> {
    OWN.iter().filter_map(|n| std::fs::read(copy.join(n)).ok().map(|b| (n.to_string(), b))).collect()
}

/// A folder name for `now_ms` (local time), sorted as it was made.
fn stamp(now_ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(now_ms)
        .single()
        .map(|t| t.format("%Y-%m-%d_%H-%M-%S").to_string())
        .unwrap_or_else(|| now_ms.to_string())
}

/// Make a copy of `app_dir` in `root` (`why`: "start", "daily", "update").
/// Ok(None): nothing to keep, or nothing changed since the newest copy.
pub fn make_copy(app_dir: &Path, root: &Path, why: &str, now_ms: i64) -> Result<Option<PathBuf>, String> {
    let files: Vec<(String, Vec<u8>)> = OWN.iter().filter_map(|n| good(&app_dir.join(n), n).map(|b| (n.to_string(), b))).collect();
    if files.is_empty() {
        // A folder just emptied: never a copy of nothing (it would push
        // a good one out).
        return Ok(None);
    }
    if let Some(newest) = copies(root).first() {
        if files_of(newest) == files {
            return Ok(None);
        }
    }
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = root.join(format!(".neu-{now_ms}"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    for (name, bytes) in &files {
        std::fs::write(tmp.join(name), bytes).map_err(|e| e.to_string())?;
    }
    let manifest = json!({
        "format": FORMAT,
        "zeit": now_ms,
        "anlass": why,
        "dateien": files.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
        "hinweis": "Sicherung des loyd.gg Overlays. Wird beim Start automatisch zurückgeholt, wenn die Daten fehlen.",
    });
    std::fs::write(tmp.join(MANIFEST), serde_json::to_vec_pretty(&manifest).unwrap_or_default()).map_err(|e| e.to_string())?;
    let mut dest = root.join(stamp(now_ms));
    let mut n = 2;
    while dest.exists() {
        dest = root.join(format!("{}_{n}", stamp(now_ms)));
        n += 1;
    }
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    prune(root);
    Ok(Some(dest))
}

/// Only the newest `KEEP` copies stay (and no half-written one).
fn prune(root: &Path) {
    for old in copies(root).into_iter().skip(KEEP) {
        let _ = std::fs::remove_dir_all(old);
    }
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(".neu-") {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// What came back from a copy.
#[derive(Debug, Default, PartialEq)]
pub struct Restored {
    pub files: Vec<String>,
    /// All of them (the folder had lost everything), not single broken ones.
    pub everything: bool,
}

/// At the start, before anything reads the files: bring back what was
/// lost (see the top). Nothing to bring back, no copy: an empty result.
pub fn restore_if_lost(app_dir: &Path, root: &Path) -> Restored {
    let all = copies(root);
    if all.is_empty() {
        return Restored::default();
    }
    let present: Vec<&str> = OWN.iter().copied().filter(|n| app_dir.join(n).exists()).collect();
    let mut out = Restored::default();
    if present.is_empty() {
        // Everything gone: the newest copy, whole.
        let _ = std::fs::create_dir_all(app_dir);
        for (name, bytes) in files_of(&all[0]) {
            if std::fs::write(app_dir.join(&name), bytes).is_ok() {
                out.files.push(name);
            }
        }
        out.everything = !out.files.is_empty();
        return out;
    }
    // Single files broken: each from the newest copy where it reads.
    for name in present {
        let path = app_dir.join(name);
        if good(&path, name).is_some() {
            continue;
        }
        if let Some(bytes) = all.iter().find_map(|c| std::fs::read(c.join(name)).ok().filter(|b| serde_json::from_slice::<Value>(b).is_ok())) {
            let _ = std::fs::rename(&path, app_dir.join(format!("{name}.kaputt")));
            if std::fs::write(&path, bytes).is_ok() {
                out.files.push(name.to_string());
            }
        }
    }
    out
}

/// The note after a restore, in `lang`.
pub fn restored_note(lang: &str, r: &Restored) -> (String, String) {
    let (title, all, some) = match lang {
        "en" => (
            "loyd.gg Overlay",
            "Your data has been restored (from the automatic backup in Documents\\loyd.gg\\Sicherung).",
            "Some of your data was damaged and has been restored from the automatic backup:",
        ),
        "fr" => (
            "loyd.gg Overlay",
            "Tes données ont été restaurées (depuis la sauvegarde automatique dans Documents\\loyd.gg\\Sicherung).",
            "Une partie de tes données était endommagée et a été restaurée depuis la sauvegarde automatique :",
        ),
        _ => (
            "loyd.gg Overlay",
            "Deine Daten wurden wiederhergestellt (aus der automatischen Sicherung in Dokumente\\loyd.gg\\Sicherung).",
            "Ein Teil deiner Daten war beschädigt und wurde aus der automatischen Sicherung wiederhergestellt:",
        ),
    };
    let text = if r.everything { all.to_string() } else { format!("{some}\n{}", r.files.join(", ")) };
    (title.to_string(), text)
}

/// At the start (app.rs, before the settings are read): bring back what was
/// lost, then say so once the app runs.
pub fn at_start(app_dir: &Path) {
    // 2.1.37b: a test build never reads the player's own copies.
    crate::loyd::note_app_dir(app_dir);
    // 2.1.37d: a test build started with "--frisch" starts as a new install (its own
    // folder emptied first – never the real app's).
    if fresh_wipe_allowed(app_dir, std::env::args().any(|a| a == "--frisch")) {
        if let Ok(entries) = std::fs::read_dir(app_dir) {
            for e in entries.flatten() {
                let p = e.path();
                let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            }
        }
        crate::loyd::diag::line("test build: started fresh (--frisch)");
    }
    let Some(root) = default_root() else { return };
    let r = restore_if_lost(app_dir, &root);
    if r.files.is_empty() {
        return;
    }
    let lang = std::fs::read(app_dir.join("settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.get("dpsMeter.language").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| "de".into());
    let (title, text) = restored_note(&lang, &r);
    crate::loyd::diag::line(&format!("backup: restored {:?} (everything: {})", r.files, r.everything));
    crate::loyd::guide::show_note(title, text);
}

/// 2.1.37d: "--frisch" empties the folder only of a test build (its folder ends in
/// ".test") – the real app and the Store package never.
pub fn fresh_wipe_allowed(app_dir: &Path, asked: bool) -> bool {
    asked && app_dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".test"))
}

/// A copy now (`why`), into Dokumente\loyd.gg\Sicherung; logged.
pub fn copy_now(app_dir: &Path, why: &str) {
    let Some(root) = default_root() else { return };
    match make_copy(app_dir, &root, why, chrono::Utc::now().timestamp_millis()) {
        Ok(Some(p)) => crate::loyd::diag::line(&format!("backup ({why}): {}", p.display())),
        Ok(None) => {}
        Err(e) => crate::loyd::diag::line(&format!("backup ({why}): {e}")),
    }
}

/// The app's folder, for a copy before an update (set at the start).
pub static APP_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// At the start and then once a day, in the background.
pub fn start(app_dir: PathBuf) {
    let _ = APP_DIR.set(app_dir.clone());
    std::thread::Builder::new()
        .name("loyd-backup".into())
        .spawn(move || {
            // A moment after the start: the settings are written by then.
            std::thread::sleep(std::time::Duration::from_secs(30));
            copy_now(&app_dir, "start");
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
                let Some(root) = default_root() else { continue };
                let newest = copies(&root)
                    .first()
                    .and_then(|c| std::fs::read(c.join(MANIFEST)).ok())
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                    .and_then(|v| v.get("zeit").and_then(Value::as_i64))
                    .unwrap_or(0);
                if chrono::Utc::now().timestamp_millis() - newest >= EVERY_MS {
                    copy_now(&app_dir, "regular");
                }
            }
        })
        .ok();
}

/// Right before an update is installed.
pub fn before_update() {
    if let Some(dir) = APP_DIR.get() {
        copy_now(dir, "update");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(name: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("loyd-backup-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (app, root) = (base.join("app"), base.join("Sicherung"));
        std::fs::create_dir_all(&app).unwrap();
        (app, root)
    }

    fn write(dir: &Path, name: &str, text: &str) {
        std::fs::write(dir.join(name), text).unwrap();
    }

    /// TEST-7: the folder emptied by an uninstall comes back whole at the
    /// next start, with the note.
    #[test]
    fn fresh_start_only_for_a_test_build() {
        assert!(fresh_wipe_allowed(Path::new("C:/x/AppData/Roaming/gg.loyd.overlay.test"), true));
        assert!(!fresh_wipe_allowed(Path::new("C:/x/AppData/Roaming/gg.loyd.overlay.test"), false), "only when asked");
        assert!(!fresh_wipe_allowed(Path::new("C:/x/AppData/Roaming/gg.loyd.overlay"), true), "never the real app");
        assert!(!fresh_wipe_allowed(Path::new("C:/x/Packages/loyd.gg_x/LocalCache/Roaming/loyd.gg.loyd.gg"), true), "never the Store package");
    }

    #[test]
    fn an_emptied_folder_comes_back() {
        let (app, root) = dirs("emptied");
        write(&app, "settings.json", r#"{"dpsMeter.language":"de","loyd.poe2.callouts":"true"}"#);
        write(&app, "poe2-progress.json", r#"{"Loydd":["G1_1-s1","G1_15-s2"]}"#);
        write(&app, "poe2-route.json", r#"{"acts":[]}"#);
        write(&app, "loyd-diagnose.log", "x");
        let copy = make_copy(&app, &root, "start", 1_000).unwrap().expect("a copy");
        assert!(copy.join("poe2-progress.json").is_file());
        assert!(!copy.join("poe2-route.json").exists(), "loyd.gg sends it anew");
        assert!(!copy.join("loyd-diagnose.log").exists());
        // Uninstalled with "Anwendungsdaten löschen".
        std::fs::remove_dir_all(&app).unwrap();
        let r = restore_if_lost(&app, &root);
        assert!(r.everything && r.files.contains(&"poe2-progress.json".to_string()));
        assert_eq!(std::fs::read_to_string(app.join("poe2-progress.json")).unwrap(), r#"{"Loydd":["G1_1-s1","G1_15-s2"]}"#);
        assert!(restored_note("de", &r).1.starts_with("Deine Daten wurden wiederhergestellt"));
        // The next start: all there, nothing to do.
        assert_eq!(restore_if_lost(&app, &root), Restored::default());
    }

    /// One file broken (half written, crash): that one comes back, the
    /// broken one kept aside; the others stay as they are.
    #[test]
    fn a_broken_file_comes_back_alone() {
        let (app, root) = dirs("broken");
        write(&app, "settings.json", r#"{"a":"1"}"#);
        write(&app, "poe2-run.json", r#"{"act":1}"#);
        make_copy(&app, &root, "start", 1_000).unwrap().unwrap();
        write(&app, "settings.json", r#"{"a":"2"}"#);
        write(&app, "poe2-run.json", "{\"act\":");
        // A broken file is never copied: the good copy stays the newest of it.
        make_copy(&app, &root, "daily", 2_000).unwrap().unwrap();
        let r = restore_if_lost(&app, &root);
        assert_eq!(r, Restored { files: vec!["poe2-run.json".into()], everything: false });
        assert_eq!(std::fs::read_to_string(app.join("poe2-run.json")).unwrap(), r#"{"act":1}"#);
        assert!(app.join("poe2-run.json.kaputt").is_file());
        assert_eq!(std::fs::read_to_string(app.join("settings.json")).unwrap(), r#"{"a":"2"}"#, "untouched");
    }

    /// `KEEP` copies stay; unchanged data makes none; an empty folder none.
    #[test]
    fn five_copies_and_none_of_nothing() {
        let (app, root) = dirs("five");
        assert_eq!(make_copy(&app, &root, "start", 1).unwrap(), None, "nothing to keep");
        for i in 0..(KEEP as i64 + 3) {
            write(&app, "poe2-best.json", &format!(r#"{{"n":{i}}}"#));
            assert!(make_copy(&app, &root, "daily", 1_000_000 * (i + 1)).unwrap().is_some());
            assert_eq!(make_copy(&app, &root, "start", 1_000_000 * (i + 1) + 5).unwrap(), None, "unchanged");
        }
        let left = copies(&root);
        assert_eq!(left.len(), KEEP);
        assert_eq!(std::fs::read_to_string(left[0].join("poe2-best.json")).unwrap(), format!(r#"{{"n":{}}}"#, KEEP + 2), "the newest first");
        std::fs::remove_dir_all(&app).unwrap();
        std::fs::create_dir_all(&app).unwrap();
        assert_eq!(make_copy(&app, &root, "daily", 99_000_000).unwrap(), None, "an emptied folder never pushes a copy out");
        assert_eq!(copies(&root).len(), KEEP);
    }

    /// Secrets never go to Dokumente (often synced to a cloud).
    #[test]
    fn no_secrets_in_the_copy() {
        let (app, root) = dirs("secret");
        write(&app, "settings.json", r#"{"dpsMeter.language":"fr","dpsMeter.streamOverlayKey":"geheim"}"#);
        write(&app, "credentials.dat", "token");
        let copy = make_copy(&app, &root, "start", 1).unwrap().unwrap();
        let s = std::fs::read_to_string(copy.join("settings.json")).unwrap();
        assert!(s.contains("dpsMeter.language"));
        assert!(!copy.join("credentials.dat").exists());
        for k in ["dpsMeter.streamOverlayKey"] {
            assert_eq!(s.contains(k), !is_secret(k), "{k}");
        }
    }

    /// A copy half written (no sicherung.json) is never used.
    #[test]
    fn a_half_written_copy_is_ignored() {
        let (app, root) = dirs("half");
        std::fs::create_dir_all(root.join("2026-12-04_10-00-00")).unwrap();
        write(&root.join("2026-12-04_10-00-00"), "settings.json", r#"{"a":"1"}"#);
        assert!(copies(&root).is_empty());
        assert_eq!(restore_if_lost(&app, &root), Restored::default());
    }

    /// "Anwendungsdaten löschen" says what it deletes, in all three
    /// languages, and stays off (Tauri's checkbox starts unchecked; ours
    /// only changes its words).
    #[test]
    fn the_uninstall_box_says_what_it_deletes() {
        let conf: Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let files = &conf["bundle"]["windows"]["nsis"]["customLanguageFiles"];
        for (lang, text) in [
            ("German", include_str!("../../nsis/German.nsh")),
            ("English", include_str!("../../nsis/English.nsh")),
            ("French", include_str!("../../nsis/French.nsh")),
        ] {
            assert!(files[lang].as_str().is_some_and(|p| p.ends_with(&format!("{lang}.nsh"))), "{lang} in tauri.conf.json");
            let line = text.lines().find(|l| l.contains("LangString deleteAppData")).expect("deleteAppData");
            assert!(["Fortschritt", "progress", "progression"].iter().any(|w| line.contains(w)), "{line}");
            assert!(!text.contains("BM_SETCHECK"));
        }
    }
}
