# Änderungen an A2Tools-Dateien

loyd.gg Overlay ist ein Fork von [A2Tools DPS Meter](https://github.com/taengu/A2Tools-DPS-Meter)
von taengu (GPL-3.0-or-later). Diese Datei listet jede Änderung an einer Datei aus A2Tools,
mit Datum und Grund (GPL-3.0 §5a). Im Code sind die Stellen mit `loyd-overlay:` markiert,
wo die Sprache Kommentare erlaubt.

Basis: A2Tools v2.1.11 (Commit `ba999b4`).

Regel: Diese Liste kurz halten. Parser (`src-tauri/src/capture/`, `combat/`, `entity/`) wird nie
geändert; Fehler dort gehen als Pull Request an upstream.

## Eigene Dateien (neu, nicht aus A2Tools)

| Datei | Inhalt |
|---|---|
| `src/loyd/theme.css` | Theme „loyd“ mit den loyd.gg-Farben |
| `PATCHES.md` | diese Liste |

## Geänderte A2Tools-Dateien

| Datei | Datum | Änderung | Grund |
|---|---|---|---|
| `src-tauri/tauri.conf.json` | 2026-12-04 | `productName` „loyd.gg Overlay“, `mainBinaryName` `loyd-overlay`, `identifier` `gg.loyd.overlay`, Fenstertitel, `bundle.publisher` „loyd.gg“ | Eigener Name, eigene App-ID (läuft neben A2Tools, eigenes Einstellungs- und WebView2-Profil, eigener MSI-Upgrade-Code) |
| `src-tauri/src/app.rs` | 2026-12-04 | `IDENTIFIER` = `gg.loyd.overlay`; Titel der Fenster Details, Settings, Fight, Battle History | muss zur App-ID passen; Produktname |
| `src-tauri/src/tray.rs` | 2026-12-04 | Tooltip im Infobereich | Produktname |
| `src-tauri/src/npcap_setup.rs` | 2026-12-04 | Titel des Npcap-Dialogs | Produktname |
| `src-tauri/src/platform/win32/screen.rs` | 2026-12-04 | Screenshot-Ordner `Bilder\loyd.gg Overlay` | Produktname |
| `index.html` | 2026-12-04 | `<title>`; lädt `src/loyd/theme.css` nach `src/styles.css` | Produktname; Theme |
| `README.md` | 2026-12-04 | Kopf mit Name „loyd.gg Overlay“ und Herkunftshinweis; Original-Text darunter unverändert | Herkunft nennen |
| `package.json` | 2026-12-04 | `dev:stop` nutzt den Ordner der neuen App-ID | App-ID |
| `public/src/js/core.js` | 2026-12-04 | Theme „loyd“ in `availableThemes` und als Standard, oben in der Theme-Liste; Standardschrift Inter; Sprachliste gefiltert auf DE/EN/FR | loyd.gg-Design; Sprachen wie loyd.gg (F12) |
| `public/src/js/i18n.js` | 2026-12-04 | `supportedLanguages` = de, en, fr; Startsprache = Windows-Sprache, wenn unterstützt | Sprachen wie loyd.gg (F12) |

## Bewusst nicht geändert

- Paket- und Crate-Namen (`a2tools-dps-meter`, `a2tools_dps_meter_lib`): sonst Konflikte bei jedem
  Merge. Die ausgelieferte Datei heißt trotzdem `loyd-overlay.exe` (`mainBinaryName`).
- Texte in `src/data/i18n/ui/*.json`, die A2Tools nennen: Sie betreffen die Online-Funktionen
  von A2Tools (Konto, Upload, Gruppe), die im Offline-Build fehlen.
- Linux-Dateien (`platform/linux/`, `kwin_rules.rs`, `packaging/`): V1 nur Windows (F14).
