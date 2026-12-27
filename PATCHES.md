# Änderungen an A2Tools-Dateien

loyd.gg Overlay begann als Fork von [A2Tools DPS Meter](https://github.com/taengu/A2Tools-DPS-Meter)
von taengu (GPL-3.0-only). Diese Datei listet die Änderungen an Dateien aus A2Tools,
mit Datum und Grund (GPL-3.0 §5a). Im Code sind die Stellen mit `loyd-overlay:` markiert,
wo die Sprache Kommentare erlaubt.

## 2.2.0 (2026-12-17): AION 2 und der A2Tools-Meter entfernt

Grund: Die App ist ab 2.2.0 eine reine App für Path of Exile 2 (Entscheidung von Loyd, 17.12.2026).
Der letzte Stand mit AION 2 liegt im Zweig `aion-archiv` (Tag `aion-final-2.1.54c`); dort gilt die Liste
unten weiter. Ab 2.2.0 werden keine A2Tools-Releases mehr gemergt.

- **Entfernt:** Paketmitschnitt und Parser (`src-tauri/src/capture/`, `combat/`, `entity/`), Kampfverlauf,
  Detail-Fenster, Plugins, Stream-Overlay, A2Tools-Konto, Uploads und Berichte, Schadenszahlen, Npcap (Abfrage,
  Installer-Seite im MSI, Prüfung beim Start), Start mit Administratorrechten, Linux-Teile, die Meter-Oberfläche
  (`index.html` mit `public/`, `src/styles.css`), die AION-2-Spieldaten (`src/data/i18n/{abnormals,dungeons,npcs,skills,specialities,ui}`
  u. a.), A2Tools-Werkzeuge, -Doku, -Workflows und -Übersetzungen des README, die JS-Tests der Meter-Oberfläche.
- **Update-Brücke (18.12.2026):** `src-tauri/tauri.conf.json` – Updater fragt zuerst
  `https://loyd.gg/app/update/latest.json`, danach GitHub (Grund: Repo soll später privat werden können, ohne dass
  installierte Apps ihre Updates verlieren; Schlüssel unverändert). Lizenzangabe überall `GPL-3.0-only` wie in
  den Paketangaben von A2Tools (`packaging/arch/PKGBUILD`, `packaging/linux/*.spec`).
- **Geändert:** `src-tauri/src/app.rs` (neu: nur Einstellungen, Symbol neben der Uhr, Updater, loyd-Module),
  `src-tauri/src/lib.rs` (Modulliste), `src-tauri/src/logging/logger.rs` (ohne Paket-Log),
  `src-tauri/src/config/settings.rs` (ohne Übernahme der Einstellungen der alten Kotlin-App `AionDPS`),
  `src-tauri/src/platform/` (nur noch Fenster, Dialoge, Tasten, Ordnerwahl; ohne Mitschnitt, Bildrate, Admin,
  A2Tools-Updater, Linux), `src-tauri/Cargo.toml` (ohne Feature `online`, ohne Hilfsprogramme und Meter-Bibliotheken),
  `src-tauri/tauri.conf.json` (kein Meterfenster, keine Datenordner im Installer, schlichte CSP),
  `src-tauri/capabilities/default.json`, `src-tauri/wix/main.wxs` (ohne Npcap-Seite), `vite.config.ts`,
  `index.html` (leerer Platzhalter, Tauri verlangt eine Seite), `README.md` (PoE2, Herkunftshinweis oben).
- **Neu:** `src-tauri/src/loyd/settings.rs` und `settings.html` (eigenes Einstellungsfenster statt der
  A2Tools-Einstellungsseite; dieselben Einstellungs-Schlüssel, alte AION-2-Einstellungen bleiben in
  `settings.json` und werden nicht mehr gelesen).
- **Bleibt:** `LICENSE` (GPL-3.0, unverändert), die Copyright-Hinweise von taengu und den Mitwirkenden,
  der Hinweis auf A2Tools in README und unter Einstellungen → Über.

## Bis 2.1.54 (mit AION 2)

Basis: A2Tools v2.1.11 (Commit `ba999b4`).

Regel bis 2.1.54: Diese Liste kurz halten. Den Parser (`src-tauri/src/capture/`, `combat/`, `entity/`)
nur ändern, wenn es nicht anders geht; solche Änderungen sind **PR-Kandidaten** für upstream.

### Eigene Dateien (neu, nicht aus A2Tools)

| Datei | Inhalt |
|---|---|
| `src/loyd/theme.css` | Theme „loyd“: Navy, violetter Schimmer, eigene Zeile gold, Wortmarke + Avatar im Kopf, Einstellungsfenster in Navy, A2Tools-Bereiche ausgeblendet (Plugins, Neuigkeiten, Feedback, Plugin-Dock-Knopf) |
| `src/loyd/fonts/` | Cormorant Garamond (SIL OFL 1.1, `LICENSE-CormorantGaramond.txt`), von loyd.gg |
| `src/loyd/logo.png` | loyd.gg-Avatar (192 px) für den Meter-Kopf |
| `src/loyd/icon-source.png` | Vorlage der App-Symbole (rund, 1024 px, aus loyd.gg `icon-512.png`) |
| `src/loyd/installer/banner.bmp`, `dialog.bmp` | Installer-Bilder im loyd.gg-Look |
| `src/loyd/installer/de-DE.wxl` | Deutsche Installer-Texte („loyd.gg Overlay starten“ u. a.) |
| `public/src/js/loydLinks.js` | Verbindet Knöpfe mit `data-loyd-url` (loyd.gg, Über) ohne Inline-`onclick`, das die CSP der App blockiert |
| `src/loyd/build-msi.mjs` | `npm run build:loyd`: Offline-Build + MSI-Name `loyd-overlay_<version>_x64.msi` |
| `src/data/i18n/loyd/{de,en,fr}.json` | Eigene Texte und Überschreibungen einzelner A2Tools-Texte (Titel, Admin-Dialog, Npcap, Unterstützen, „Netzwerk“, frz. „Compteur“, Über) |
| `src-tauri/src/loyd/mod.rs`, `identity.rs` | Eigenes Modul: unbenanntes „Du“ benennen, nur wenn eindeutig: gespeicherte Charaktere nach Server + Klasse gefiltert, dann eigene Werte (EStat) gegen die gespeicherten abgleichen; ohne klaren Treffer kein Name („Einmal Gebiet wechseln…“); nie eine ID speichern; Puppe mit verpasstem Erscheinen, die A2Tools an den HP erkennt, bekommt den Code der Trainingspuppe (Name + Puppen-Regeln). 5 Tests |
| `src-tauri/src/loyd/poe2/` (`mod.rs`, `parser.rs`, `run.rs`, `tail.rs`, `server.rs`, `page.html`) | Spiel-Modul Path of Exile 2: liest nur `Client.txt`, Akt-Splits, Todeszähler (nur eigener Charakter), Stufe; OBS-Seite auf `http://127.0.0.1:18732/poe2`; Overlay-Fenster (ohne App-Rechte, Klicks gehen durch), sichtbar solange PoE2 läuft; Tasten siehe `keys.rs`; Begriffe-Suche (Knopf 🔍 oder eigene Taste) über `/poe2/glossary`. 13 Tests + 1 Replay-Test mit echter Client.txt (nur lokal) |
| `src/data/poe2/patterns.json` | Log-Muster als Vorlagen (DE belegt, EN/FR vorläufig); Kopie in `%APPDATA%\gg.loyd.overlay\poe2-patterns.json` überschreibt ohne neuen Build |
| `src-tauri/src/loyd/identity.rs` (neu gefasst 2026-12-04) | Eigenes Gedächtnis `loyd-memory.json`: vom Spiel genannte Charaktere (Name, Klasse, Server, Werte) und gesehene Puppen (Karte + Nummer). Name für ein unbenanntes „Du“: Charakter deiner Klasse; mehrere → Werte entscheiden; sonst keiner. Vorher (Gedächtnis leer): gespeicherter Name `dpsMeter.userName`. Puppe: gemerkte Nummer oder HP-Verhalten |
| `src-tauri/src/loyd/diag.rs` | `loyd-diagnose.log`: jede Entscheidung zu Name/Puppe mit Grund, immer an, max. 512 KB |
| `src-tauri/src/loyd/poe2/keys.rs` | PoE2-Tasten aus den Einstellungen (`loyd.poe2.key.*`): jede Taste, auch Einzeltasten und Maus-Seitentasten (Maus über einen nur beobachtenden Low-Level-Hook); Standard nur F7 = Overlay ein/aus; Zurücksetzen mit Doppeldruck. **Tasten nur, solange PoE2 läuft** (`wanted`, alle 0,5 s geprüft), beim Beenden sofort freigegeben. Test `keys_only_while_the_game_runs` |
| `src-tauri/src/loyd/aion_keys.rs` | Die Meter-Tasten (A2Tools) nur, solange AION 2 läuft: prüft alle 0,5 s, registriert beim Start des Spiels, gibt beim Beenden sofort frei. Test `meter_keys_only_while_aion_runs` |
| `src-tauri/src/loyd/mouse.rs` | Maus-Seitentasten für beide Spiele: ein nur beobachtender Low-Level-Hook, jedes Spiel setzt und gibt nur seine eigenen Tasten frei. 2 Tests |
| `src-tauri/src/loyd/tray.rs` | Menü am Symbol neben der Uhr: Öffnen, Mit Windows starten (Run-Schlüssel, ab Werk aus), Einstellungen, Beenden; Klick = Öffnen; Hinweis beim ersten Schließen. 1 Test |
| `src-tauri/src/loyd/update.rs`, `src/loyd/release-notes.json` | Automatische Updates (Tauri-Updater, signiert): Prüfung beim Start und alle 4 h, Laden im Hintergrund, Installieren nie während ein Spiel läuft, danach einmal „Was ist neu?“ (DE/EN/FR); still ohne Internet; Einstellungen „Automatisch aktualisieren“, „Jetzt nach Updates suchen“. 1 Test; lokal geprüft 2.1.13 → 2.1.14 |
| `src-tauri/src/loyd/i18n_check.rs` | Nur Tests: jeder unserer Texte auf Deutsch, Englisch, Französisch (JSON, Einstellungen-Skripte, index.html, PoE2-Karte, Startseite). 3 Tests |
| `src-tauri/src/loyd/poe2/areas.rs` | Gebiets-Sammler: jede Gebietszeile der Client.txt (Kennung, Name, Stufe, Akt, Reihenfolge, Zeit; kein Chat, keine Namen) → `poe2-areas.json` und `Dokumente\loyd.gg\gebiete-gesammelt.json` mit Zuordnung Route-Platzhalter → echte Kennung (Name = sicher, Akt+Stufe = unsicher markiert). 4 Tests + Replay deiner Client.txt |
| `src-tauri/src/loyd/poe2/bosses.rs`, `src/data/poe2/bosses.json`, `bosses-fields.json` | Boss-Kasten: Schaden, was hilft, 3 Ausweich-Tipps, „Ganzer Guide“ (nur loyd.gg-Seiten), aus loyd.gg-`bosses.json` (Kopie, eingebaut, Feldnamen anpassbar). 3 Tests |
| `src-tauri/src/loyd/poe2/callouts.rs`, `callout.html`, `src/data/poe2/callouts.json` | „Jetzt ausweichen“: Boss-Sätze aus der Client.txt → kurze große Einblendung (eigenes durchklickbares Fenster); Liste als Datei (aktiv/Kandidaten), später von loyd.gg. Nur Vergleich, nichts gespeichert. 4 Tests + Replay |
| `src-tauri/src/loyd/backup.rs` | Automatische Sicherung der eigenen Daten nach `Dokumente\loyd.gg\Sicherung` (Start, täglich, vor Updates; 5 Stände; ohne Geheimnisse, ohne Kampfverlauf); beim Start zurückholen, wenn alles fehlt oder eine Datei kaputt ist, mit kurzer Meldung. 6 Tests |
| `src-tauri/src/loyd/poe2/items.rs`, `item.html`, `src/data/poe2/item-stats.json` | Item-Check (PoE2): Strg+C im Spiel → Zwischenablage lesen (nur wenn PoE2 vorn ist und der Text ein Item ist), Eigenschaften erklärt (offizielle Texte der GGG-Handelsseite DE/EN/FR + eigene Erklärungen), einfache Einschätzung; eigenes Fenster neben der Karte, Esc/×/Klick ins Spiel schließt. 5 Tests |
| `src-tauri/src/loyd/poe2/builds.rs`, `src/data/poe2/builds.json`, `builds-fields.json`, `builds-extra.json` (2.1.23: Auto-Aufholen nach Stufe, Fortschritt pro Build, Empfehlung/für wen/Prüfungen, Lücken in `ab` gefüllt; Meilensteine, Rückblick, Töne, QR-Code mit Crate `qrcode`) | Build-Begleiter: Build je Charakter wählen (loyd.gg builds.json, Kopie eingebaut), bei jedem Stufenaufstieg nächster Passivpunkt / neue Gemmen / Aszendenz, auf der Karte nächster Punkt und Gemme, Haken, „Ich bin weiter“, Guide-Link. 3 Tests (echte Datei, Stufe 1→40) |
| `src-tauri/src/loyd/recap.js`, `src-tauri/src/loyd/poe2/img.rs`, `src/loyd/poe2img/` | Rückblick als Bild (9:16 / 4:5); Klassen-, Aszendenz- und Akt-Bilder mitgeliefert (© GGG über loyd.gg, nicht GPL, siehe poe2img/QUELLE.md) |
| `src-tauri/src/loyd/guide.rs`, `panel.html`, `src/data/features.json`, `src/data/poe2/tips.json` | Einführung beim ersten Spielstart, „Was kann die App?“ (NEU/BALD), Tipps auf der PoE2-Karte, NEU an Knöpfen bis zur ersten Nutzung, eigenes dunkles Fenster für „Was ist neu?“; Listen als Dateien. 3 Tests |
| `src-tauri/src/loyd/npcap.rs`, `public/src/js/loydNpcap.js` | Npcap fehlt: Hinweis im AION-Meter (Download-Knopf npcap.com, 3 Schritte), alle 3 s neu prüfen, Aufzeichnung startet ohne Neustart |
| `src-tauri/nsis/{German,English,French}.nsh` | Kopien der Tauri-NSIS-Texte; nur `deleteAppData` klarer beschriftet |
| `src/loyd/release.mjs` | Veröffentlichen auf GitHub (`Loyd001/loyd-overlay`): Probelauf ohne `--wirklich`; prüft vorher, dass keine Mitschnitte, Schlüssel, Logs im Repository oder in der Geschichte sind |
| `src-tauri/src/loyd/games.rs`, `src-tauri/src/loyd/start.html` | Spielerkennung alle 0,5 s: AION 2 läuft → Meter, PoE2 läuft → Karte, beide → das im Vordergrund; kein Spiel → Startseite mit Kacheln (Klick öffnet die Ansicht von Hand); Spiel in den Einstellungen ausblendbar (`loyd.games.<id>.hidden`). Neues Spiel = Eintrag in `GAMES`. Fenster mit denselben WebView2-Schaltern wie der Meter (`share_process`), sonst baut WebView2 sie nicht; hält den Meter verdeckt, solange AION 2 nicht dran ist. 7 Tests |
| `public/src/js/loydGames.js` | Einstellungen → Verbindung → Spiele: Schalter je Spiel |
| `src-tauri/src/loyd/poe2/glossary.rs` | Begriffe DE↔EN↔FR von `loyd.gg/data/poe2/glossary.json` (Format `name`/`text` je Sprache, `deGeprueft`; erste Fassung liest weiter), Kopie im App-Ordner, eingebaute Datei als Rückfall; ungeprüfte deutsche Namen auf der Karte markiert |
| `src-tauri/src/loyd/poe2/run.rs` (Spielzeit, 2026-12-04) | Uhr zählt nur Spielzeit: Pause, Spiel zu oder > 10 Min ohne Zeile in der Client.txt zählen nicht; Zeiten aus den Zeitstempeln der Client.txt. Bestzeit je Akt über alle eigenen Charaktere, mit Gebiets-Marken für „an dieser Stelle“; Kampagnen-Bestzeit. Lokal: `poe2-best.json`, `poe2-times.json` |
| `src-tauri/src/loyd/poe2/share.rs` | Teilen-Bild (1080×1920, auf der Seite gezeichnet, eigenes Design) als PNG unter Bilder\loyd.gg; Kopieren in die Zwischenablage macht die Seite. Nichts wird hochgeladen |
| `public/src/js/loydPoe2Keys.js` | Einstellungen → Tastenkürzel → Block „Path of Exile 2“: Taste/Maus-Seitentaste aufnehmen, entfernen, Hinweis bei vermuteter Doppelbelegung |
| `public/src/js/loydMeter.js` | Meter: Gruppen-DPS groß + Kampfzeit + Gruppen-Tode + Versuchszähler unter dem Titel; Spaltenköpfe; aktueller DPS (8 s) je Spieler. Hängt sich an `DpsApp.updateMeterTotalBar` |
| `src-tauri/src/loyd/poe2/route.rs` | PoE2-Route („Was jetzt?“): Laden von `loyd.gg/data/poe2/route.json` (Feature `loyd-net`), Kopie im App-Ordner, eingebaute Kopie als Rückfall; Feldnamen aus `route-fields.json` (loyd.gg-Format: `nr`, `type`, `miss`, `rewards`, `idSicher`); Route v2 (Dez. 2026): Feldnamen mit Alternativen `a|b` (z. B. `permanent|miss`); `optional` als Feld (Text nur als Rückfall), `town`, `aktBoss` (hervorgehoben), `frueher` (Fortschritt wird auf neue Kennungen übertragen), `clientNames` (Namenssuche), `next` als Gebiet/Akt; Zählregel „x von y“ in `route-fields.json` (`counting`); Boss-Gebiet nur mit einem nicht optionalen Boss-Schritt; Gebiet über ID (nur wenn `idSicher`), sonst über den Namen in jeder Sprache; Belohnungen und „Nicht verpassen“-Warnung beim Verlassen; Fortschritt je Charakter, Aufholen |
| `src/data/poe2/route.json`, `route-fields.json`, `glossary.json` | Eingebaute Platzhalter (Akt-1-Gebiets-IDs aus echter Client.txt) und Feldnamen |
| `src/data/aion/app-season2.json` (2.1.54) | Kopie von loyd.gg `/data/aion/app-season2.json` (nur Klassen und Kampfkraft-Grenzen) als Rückfall für das Season-2-Fenster, wenn loyd.gg nicht erreichbar ist; keine Grenzen und keine Arcana-Sets im Code |
| `src/data/poe2/trade-items.json` (2.1.54) | Basistypen und Unique-Namen der GGG-Handelsseite je Sprache (`fetch-poe2.mjs --trade`): Item-Check erkennt die Sprache des Item-Namens (PoE2 1.0: englische Item-Namen im deutschen Spiel) |
| `src-tauri/src/loyd/meter_auto.rs` (2.1.54) | AION-2-Meter ohne Umschalten: Modus nach dem, was du triffst (Puppe → TRAIN, Boss → BOSS, sonst Ziel), Pause bis zum neuen Kampf einstellbar (`loyd.meter.newFightS`, `loyd.meter.autoMode`); die Meter-Seite folgt dem Ereignis `loyd-meter-mode` (`loydMeter.js`). Einstellungen in `loydGames.js`. 2 Tests |
| `PATCHES.md` | diese Liste |

### Geänderte A2Tools-Dateien

| Datei | Datum | Änderung | Grund |
|---|---|---|---|
| `.gitignore` | 2026-12-04 | Abschnitt loyd-overlay: Build-Ordner, Schlüssel (`*.key`, `*.key.password`), Mitschnitte, `Client*.txt`, Paketaufnahmen, Diagnose-Log | darf nie ins öffentliche Repository |
| `src-tauri/Cargo.toml` | 2026-12-04 | `tauri-plugin-updater` (optional, Feature `loyd-net`); Version | eigene Updates |
| `src-tauri/src/tray.rs` | 2026-12-04 | Menü und Klick aufs Symbol aus `loyd::tray` | Öffnen / Mit Windows starten / Beenden (TEST-3) |
| `src-tauri/tauri.conf.json` (Hauptfenster) | 2026-12-04 | Meter `visible: false`, `skipTaskbar: true`; Version 2.1.12 (auch package.json, Cargo.toml); 2.1.13: zusätzlich NSIS-Installer „nur für mich“ (keine Windows-Abfrage, auch bei Updates), `createUpdaterArtifacts`, Updater (öffentlicher Schlüssel, Adresse der GitHub-Releases, 2.1.16: `Loyd001/loyd-overlay`); 2.1.16: NSIS `customLanguageFiles` (`src-tauri/nsis/*.nsh`, Kopien der Tauri-Texte; nur „Anwendungsdaten löschen“ heißt jetzt „Auch meine Daten löschen (Fortschritt, Zeiten, Einstellungen)“, bleibt ab Werk aus) | Meter blitzt ohne AION nicht auf, kein Taskleisten-Eintrag; eigene Versionsnummern je Installer |
| `src-tauri/tauri.conf.json` | 2026-12-04 | `productName` „loyd.gg Overlay“, `mainBinaryName` `loyd-overlay`, `identifier` `gg.loyd.overlay`, Fenstertitel, `bundle.publisher` „loyd.gg“; WiX `language` de-DE mit `localePath`, `bannerPath`, `dialogImagePath` | Eigener Name und App-ID; Installer deutsch im loyd.gg-Look |
| `src-tauri/icons/*` (ohne android/ios) | 2026-12-04 | Neu erzeugt aus `src/loyd/icon-source.png` (`npx tauri icon`) | loyd.gg-Symbol statt A2Tools |
| `src-tauri/wix/main.wxs` | 2026-12-04 | Npcap-Seite deutsch, ohne „Npcap installieren“-Haken (`A2T_INSTALL_NPCAP` = 0) | Offline-Build lädt Npcap nicht herunter |
| `src-tauri/src/app.rs` | 2026-12-04 | `IDENTIFIER` = `gg.loyd.overlay`; Fenstertitel; `crate::loyd::start(app, app_data_dir, …)` nach dem Laden der Charakterbögen; 2026-12-04: Tasten nur bei laufendem AION 2 (`apply_global_hotkeys` fragt `loyd::aion_keys`, Start des Beobachters nach `apply_global_hotkeys`), Standard „Meter ein/aus“ = F9 statt Strg+Alt+Hoch; Maus-Seitentasten (Mouse4/5) als Meter-Tasten: `hotkey_of` liest sie, `start_hotkeys` gibt sie an `loyd::mouse`, `apply_global_hotkeys` gibt sie frei; Meter nur sichtbar, solange AION 2 das gezeigte Spiel ist oder von Hand geöffnet (`closed_or_solo` fragt `loyd::games::visible`); Schließen des Meters versteckt ihn (statt Beenden), erster Schließen-Hinweis (`loyd::tray::closed`); zweiter Start öffnet wie „Öffnen“ am Symbol (Startseite bzw. Ansicht des laufenden Spiels) statt nur den Meter; Sicherung zurückholen (`loyd::backup::at_start`) gleich nach `apply_pending`, bevor Einstellungen gelesen werden (2.1.16); `loyd::start` erst nach `app.manage(AppState)` (die neuen Fenster und der Updater lesen den Zustand; vorher Panics „state() called before manage()“); Updater-Plugin `loyd::update::plugin()` | App-ID; Produktname; eigene Module (Identität, PoE2); Nutzerwunsch: Tasten nur im passenden Spiel, eine einfache Taste |
| `src-tauri/Cargo.toml` | 2026-12-04 | Feature `loyd-net = ["desktop", "dep:reqwest"]` | nur HTTP für loyd.gg-Datendateien, ohne A2Tools-Onlinedienste |
| `src-tauri/src/lib.rs` | 2026-12-04 | `mod loyd;` | eigenes Modul einhängen |
| `src-tauri/src/tray.rs` | 2026-12-04 | Tooltip | Produktname |
| `src-tauri/src/npcap_setup.rs` | 2026-12-04 | Dialogtitel | Produktname |
| `src-tauri/src/platform/win32/screen.rs` | 2026-12-04 | Screenshot-Ordner `Bilder\loyd.gg Overlay` | Produktname |
| `src-tauri/src/platform/win32/admin.rs` | 2026-12-04 | `wants_admin`: nur an, wenn ausdrücklich „true“ (vorher ab Werk an) | Admin braucht nur die FPS-Anzeige; die Windows-Abfrage bei jedem Start war ein Stolperstein (TEST-3) |
| `src-tauri/src/combat/data_storage.rs` | 2026-12-04 | Puppen-Regel (DoT-Ticks nach dem letzten direkten Treffer zählen nicht, Kampfzeit endet dort) auch für Ziele, deren Erscheinen der Meter verpasst hat (kein NPC-Code, kein Boss, kein Spieler) und nur für Spieler, die das Ziel schon direkt getroffen haben (reine DoT-Schäden zählen weiter); 1 neuer Test, 1 Test angepasst | TEST-2: 290,5k statt 304,2k DPS, weil die Puppe ohne Spawn nicht erkannt wurde. **PR-Kandidat** |
| `src-tauri/src/combat/data_storage.rs` (2) | 2026-12-04 | `current_map_id()` (nur lesen) | Puppen-Gedächtnis je Karte |
| `src-tauri/src/combat/data_storage.rs` (3) | 2026-12-17 | `set_idle_reset_ms` (5–60 s, statt fest 30 s); ein Boss behält mindestens 30 s. Ungesetzt wie bisher 30 s | TEST-54 (Loyd): nach einer kurzen Pause soll ein neuer Kampf beginnen, einstellbar wie bei Questlog (`loyd/meter_auto.rs`). **PR-Kandidat** |
| `src-tauri/src/combat/dps_calculator.rs` | 2026-12-04 | Test `hover_omits_timelines…`: Ziele als gesehene Gegner registriert | folgt aus der Regel oben |
| `index.html` | 2026-12-04 | `<title>`; lädt `src/loyd/theme.css`, `loydLinks.js`, `loydPoe2Keys.js`, `loydMeter.js`; PoE2-Block unter Tastenkürzel; Knopf „loyd.gg“ statt „A2Tools.app“; Bereich „Über“ (Herkunft A2Tools, GPL-3.0; PoE2: OBS-Adresse, Tastenkürzel, GGG-Hinweis, Quellen der Log-Muster); Block „Spiele“ oben unter Verbindung (`loydGames.js`); Platzhalter „Meter ein/aus“ F9 | Produktname, Theme, Herkunft |
| `README.md` | 2026-12-04 | Kopf mit Name „loyd.gg Overlay“ und Herkunftshinweis; Original-Text darunter unverändert | Herkunft nennen |
| `package.json` | 2026-12-04 | `dev:stop` mit neuer App-ID; Skript `build:loyd` | App-ID; Installer-Name |
| `public/src/js/tauriBridge.js` | 2026-12-04 | Standard „Meter ein/aus“ = F9 (Anzeige und „Standard wiederherstellen“); Tastennamen Mouse4/Mouse5 (VK_XBUTTON1/2) | passend zu `HOTKEY_DEFAULTS` in app.rs |
| `public/src/js/core.js` | 2026-12-04 | Theme „loyd“ Standard und oben; Standardschrift Inter; Sprachliste DE/EN/FR; Discord → discord.gg/loyd; Unterstützen → twitch.tv/loyd; Versionslink → „Über“; Titelzeile beim Sprachwechsel neu zeichnen (TRAIN/„Identifiziere dich“); Admin-Haken Standard an; vom Backend vergebenen Namen als eigenen übernehmen, solange das Spiel keinen nennt; ab Werk an: Gesamtschaden-Spalte und Tode je Spieler (Anzeige-Vergleich); Anzeige-Standard „Meter ein/aus“ = F9; Tastenaufnahme nimmt Maus-Seitentasten an (Mouse4/5) und verhindert dabei Zurück/Vor; Netzwerk-Anzeige: fehlender Port nicht als „null“, Automatik ohne gefundenen Adapter als „Automatisch: wartet auf AION 2“ statt des ersten Adapters der Liste (Upstream-PR-Kandidat); Admin-Haken ab Werk aus | loyd.gg-Design und -Links; Fehler TEST-2 Punkt 5 |
| `public/src/js/i18n.js` | 2026-12-04 | Sprachen de/en/fr; Startsprache = Windows-Sprache; loyd-Texte (`i18n/loyd/<lang>.json`) über die A2Tools-Texte legen | F12; eigene Texte ohne A2Tools-Dateien zu ändern |
| `public/src/js/battleTime.js` | 2026-12-04 | Nach 3 s ohne Treffer zeigt die Uhr die echte Kampfzeit statt der weitergetickten | TEST-2: 1:04 statt 1:01. **PR-Kandidat** (vor dem Release, F-Entscheidung 2026-12-04) |
| `public/src/js/skillIcons.js` | 2026-12-04 | Skill-Symbole nur vom Spiele-CDN, nicht mehr zuerst von a2tools.app | nichts an a2tools.app senden |

| `src-tauri/src/npcap_setup.rs` | 2026-12-04 | Ohne `online`: statt Meldung beim Start `loyd::npcap::wait_for` (wartet auf Npcap, startet dann ohne Neustart) | Npcap-Hinweis im Meter statt englischer Abfrage |
| `src-tauri/src/app.rs` (Npcap) | 2026-12-04 | `npcap_available` über `loyd::npcap::available()` | eigener Einhängepunkt |
| `public/src/js/tauriBridge.js` (Npcap) | 2026-12-04 | `npcap-missing`/`npcap-installed` an `window.loydNpcap` | Hinweis im Meter statt `confirm` |
| `index.html` (Skript) | 2026-12-04 | `loydNpcap.js` eingebunden | Npcap-Hinweis |
| `index.html` (Unterstützen) | 2026-12-15 | Knopf „Unterstützen“ in den Einstellungen: ❤️ statt Kaffeetassen-Bild | Loyd: kein Kaffee-Bezug |
| `src-tauri/src/app.rs` (Einstellungsfenster) | 2026-12-06 | Höhe höchstens 92 % des Bildschirms (`loyd::poe2::max_height`) statt fest 820 | Auf 1366×768 und bei 150 % Skalierung ragte das Fenster unten aus dem Bildschirm |
| `src-tauri/src/app.rs` (Befehlsliste) | 2026-12-05 | Befehl `loyd::poe2::loyd_poe2_log` registriert | Einstellungen → Über zeigt die Log-Datei, die das PoE2-Modul gerade liest (die gespeicherte Einstellung kam im Einstellungsfenster nicht an, TEST-23/24) |
| `src-tauri/src/tray.rs` (`spawn`) | 2026-12-05, geändert 2026-12-06 | Test-Builds (Kennung endet auf `.test`) legen wieder ein Symbol an, mit Tooltip „loyd.gg Overlay – TESTVERSION“ (2.1.37b) | 2026-12-05: Geister-Symbole hart beendeter Test-Instanzen (TEST-24); 2026-12-06: ohne Symbol ließ sich die Testversion nur über den Task-Manager beenden (TEST-29) |
| `.github/workflows/windows-release.yml`, `arch-package.yml`, `ci.yml`, `slice-v3-convert.yml` (gelöscht) | 2026-12-06 | Die vier A2Tools-Workflows entfernt; im Branch `loyd` bleibt nur der eigene `loyd-release.yml` | Sie sollen nie laufen, auch nicht bei Pull Requests (A2Tools-Secrets, A2Tools-Builds). Beim Upstream-Merge: Änderungen an diesen Dateien verwerfen (gelöscht lassen) |
| `src-tauri/Cargo.toml` (Features) | 2026-12-05 | Feature `store` (= `loyd-net`, Store-Paket) | MSIX für den Microsoft Store: eigener Updater aus, Autostart über die StartupTask des Pakets |
| `src-tauri/build.rs` | 2026-12-06 | `/DELAYLOAD:comctl32.dll` + `delayimp.lib` (nur Windows/MSVC) | Die Unit-Tests (ohne Common-Controls-6-Manifest) brachen mit STATUS_ENTRYPOINT_NOT_FOUND (TaskDialogIndirect aus einer Abhängigkeit) ab; die App lädt comctl32 jetzt beim ersten Gebrauch, sonst unverändert |
| `public/src/js/i18n.js` (Namen) | 2026-12-08 | `loydShown`: AION-2-Namen (Effekte, Gegner, Fertigkeiten, Dungeons) beim Laden für die Anzeige umschreiben: „Bann“ → „Fessel“, „Verbannte“ → „Ausgestoßene“, „Gebannte“ → „Gefesselte“; Dateien unverändert | Loyds Regel: das Wort „Bann“ nirgends sichtbar (Test `loyd::words`) |
| `src-tauri/src/i18n/lookup.rs` | 2026-12-08 | `get_npc_name` gibt den Namen durch `loyd::words::shown` (nur mit Feature `desktop`) | dieselbe Regel für Gegnernamen aus Rust |
| `src/data/i18n/{abnormals,dungeons,npcs,skills,specialities}/*.json`, `src/data/abnormals.json`, `src/data/dungeon_bosses.json` | 2026-12-17 | Unverändert aus A2Tools **v2.1.26** übernommen (nur Daten, kein Code-Merge): Skill-, Buff-, NPC- und Dungeon-Namen des Aion-2-Patches vom 16.12. (Season 2), u. a. alle Faustkämpfer-Fertigkeiten auf DE/FR, umbenannte Buffs (Furor, Tempest's Call), neue Dungeons/NPCs | Season 2; Formate gleich wie v2.1.11. Beim nächsten echten Upstream-Merge entstehen hier keine Konflikte (Dateien = v2.1.26) |
| `src-tauri/Cargo.toml` (windows-Features) | 2026-12-13 | `Services_Store`, `Foundation_Collections`, `ApplicationModel` | 2.1.48: Das Store-Paket fragt den Microsoft Store, ob es ein Update gibt (nur fragen, nie installieren; `loyd/store.rs`) |
| `src-tauri/Cargo.toml` (windows-Features) | 2026-12-27 | `Win32_UI_Controls`, `Win32_Globalization` | 2.4.0: eigener Hinweis-Kasten (`loyd::retry`), wenn WebView2 fehlt, in der Sprache von Windows |
| `src-tauri/src/app.rs` (`run`) | 2026-12-27 | vor dem ersten Fenster `loyd::retry::webview_there()` | 2.4.0, Meldung 34: ohne WebView2 kommt ein Satz mit „Nochmal versuchen“ statt gar nichts |
| `src-tauri/src/i18n/lookup.rs` (Namenslücken) | 2026-12-17 | `SkillLookup::fill`; `load_language` legt `loyd::name_gaps` (`src/data/i18n/loyd-gaps.json`, erzeugt von `src/loyd/name-gaps.mjs`) über die Skill-Namen (nur mit Feature `desktop`) | TEST-54 Schritt 6b: 11440037/38 hießen auf DE/FR noch „Upward Strike“ (auch in A2Tools v2.1.26 und main) und standen als eigene Zeile neben „Aufwärtsschlag“. **PR-Kandidat** (Daten-Fix an A2Tools) |
| `public/src/js/i18n.js` (Namenslücken) | 2026-12-17 | `loydGaps`: dieselbe Datei über Skill- und Buff-Namen der Seiten | wie oben, auch unten bei „Wirkungen“ und bei den Buffs |
| `public/src/js/details.js` | 2026-12-17 | Ø DPS über dieselbe Zeit wie die DPS der Liste (längster Kampf der gezeigten Ziele statt Summe); Buff-Ziel mit `\|\|` statt `??` (Ziel 0 im TRAIN-Modus), sonst das zuletzt getroffene Ziel; ohne Auswahl das zuletzt getroffene statt das erste Ziel; Uhrzeit DE/FR 24 h; „Mob #“ übersetzt, im Verlauf der NPC-Name aus `mobCode`; Namensspalte wächst bis zum längsten Namen, wenn Platz ist | TEST-54 Schritt 6b (keine Buffs, drei DPS-Werte, „8:30 PM“, „MOB #22241“, abgeschnittene Namen). Buff-Ziel und Ø DPS: **PR-Kandidat** |
| `public/src/js/core.js` (Details öffnen) | 2026-12-17 | TRAIN öffnet die Details auf der zuletzt getroffenen Puppe statt auf „alle Ziele“; „Mob #“ übersetzt | TEST-54 Schritt 6b: „alle Ziele“ nahm frühere Gegner mit (drei DPS-Werte, keine Buffs) |
| `src/data/i18n/loyd/{de,en,fr}.json` (`details.mode`) | 2026-12-17 | DMG/HEAL → Schaden/Heilung, Damage/Healing, Dégâts/Soins (A2Tools hat dafür keine Texte) | TEST-54 Schritt 6b |

| `src/loyd/theme.css` (Logs senden) | 2026-12-04 | „Logs an Entwickler senden“ ausgeblendet | schickt Paketprotokolle an A2Tools (fremde Namen), weiße Windows-Rückfrage |

### Bewusst nicht geändert

- Paket- und Crate-Namen (`a2tools-dps-meter`, `a2tools_dps_meter_lib`): sonst Konflikte bei jedem
  Merge. Die ausgelieferte Datei heißt trotzdem `loyd-overlay.exe` (`mainBinaryName`).
- `src/data/i18n/ui/*.json`: unverändert; Überschreibungen kommen aus `src/data/i18n/loyd/`.
  Texte, die A2Tools nennen und nur Online-Funktionen betreffen, bleiben (im Offline-Build unsichtbar).
- Der Npcap-Dialog im Rust-Code liest die A2Tools-Texte (nur Online-Build).
- Linux-Dateien (`platform/linux/`, `kwin_rules.rs`, `packaging/`): V1 nur Windows (F14).
