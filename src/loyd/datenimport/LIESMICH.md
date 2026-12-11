# Datenimport Path of Exile 2 1.0 (seit 2.1.41)

Alles läuft aus diesem Ordner (`app/src/loyd/datenimport/`), mit Node 18+. Nichts davon wird mit der App ausgeliefert.

## Quellen
- **Passivbaum:** GGGs eigener Export, `github.com/grindinggear/poe2-skilltree-export` (jede Version ist ein Commit auf
  `main` mit der Versionsnummer als Text, die Datei heißt `data.json`). Kein Umweg mehr über Path of Building.
- **Gemmen-Stufen/-IDs:** GGG exportiert keine Gemmen → Path of Building `Data/Gems.lua` (nur mit `--gemmen`).
- **Deutsche/französische Namen:** poe2db.tw (Spieltexte, wie bisher bei den Passiv-Namen).
- **Neue Basistypen:** GGGs Handelsseite (`/api/trade2/data/items`, englisch – Filter brauchen englische Namen).
- **Gebiete Akt 5–6:** das Spiel-Log, wie es die App sammelt (`poe2-areas.json` im Datenordner der App).
- Die Spieldateien selbst liest kein Skript: sie sind gepackt (Oodle), dafür bräuchte es fremde Werkzeuge.

## Befehle, wenn die 1.0-Daten da sind (in dieser Reihenfolge)
1. `node import-1-0.mjs` – schaut bei GGG nach. „Noch keine neuen Baum-Daten“ → später nochmal.
   Sonst entsteht `ausgabe-<Version>/` mit `passivbaum.json`, `baum-umzug.json`, `build-ids.json`, `bericht.md`.
2. `bericht.md` lesen: je Build „ok“ oder „⚠️ PRÜFEN“ (Punkte, die es nicht mehr gibt – nie geraten).
3. `node import-1-0.mjs --schreiben --gemmen` – schreibt Baum, Umzug, Spiel-IDs und Gemmen-Stufen nach `src/data/poe2/`.
4. Neue Passiv-Namen auf Deutsch/Französisch: `ausgabe-<Version>/fehlende-namen.json` mit
   `node ../passivbaum/names.mjs ausgabe-<Version>/fehlende-namen.json ausgabe-<Version>/namen-neu.json` holen, die Datei
   mit `namen-i18n.json` zusammenführen, dann `node ../passivbaum/make-baum.cjs …` erneut (dauert ~1,5 s je Name).
5. `node namen-1-0.mjs --schreiben` – Klassen/Aszendenzen und umbenannte Gemmen auf Deutsch/Französisch, neue
   Basistypen in den Filter.
6. Nach dem ersten Spielen in Akt 5–6: `node gebiete-1-0.cjs %APPDATA%\gg.loyd.overlay.test\poe2-areas.json` – Liste
   der neuen Gebiete für route.json (loyd.gg).
7. `cd ../../../src-tauri` und `CARGO_TARGET_DIR=target-loyd cargo test --lib --no-default-features --features desktop,loyd-net`.
8. loyd.gg: Builds mit `fehlt`-Punkten anpassen; danach in `app-config.json` `"poe2_build_hinweis": false`.

## Probelauf (prüft die ganze Kette)
`node import-1-0.mjs --probelauf` – lädt 0.5.5 von GGG, baut alles neu und vergleicht mit unseren Dateien
(Knoten, Verbindungen, Namen, Klassen-Varianten, Starts, Spiel-IDs) und prüft „umgezogen“/„fehlt“ an einem
ausgedachten Baum. Ergebnis 11.12.2026: OK (Orte bis 7 px anders, weil Path of Building sie selbst rechnete; bei GGG
fehlen 2 Ritualistin-Punkte, die keiner unserer Builds nutzt).

## Dateien
- `ggg-baum.cjs` – GGG-`data.json` → `tree.json` (Form wie bisher; Auszeichnungen wie `[Jewel] Socket` entfernt).
- `namen-aus-baum.cjs` – unsere deutschen/französischen Passiv-Namen weiterverwenden, fehlende auflisten.
- `umzug.cjs` – je Build, geprüft nach Nummer UND Name (GGG hat in 1.0 alte Nummern für andere Punkte vergeben): bleibt / umgezogen (nächster Punkt gleichen Namens) / fehlt (auch: Nummer jetzt ein anderer Punkt – nie übernommen), Waffenset-Punkte extra → `baum-umzug.json`. Test ohne Netz: `node umzug.test.cjs`.
  (die App liest sie: `baum.rs moved`) und `bericht.md`.
- `import-1-0.mjs` – alles zusammen, `--probelauf`, `--schreiben`, `--gemmen`, `--version`, `--aus`.
- `namen-1-0.mjs`, `gebiete-1-0.cjs` – siehe oben.
- `../../data/poe2/builds-1-0-geruest.json` – Gerüst für die ersten Duellant-/Schatten-Builds (nicht in der App).

## 2.1.43: Builds vom loyd.gg-Chat einlesen (Waffenmeister, Infiltrator, Ritter, Assassine)

- Format: wie `BEISPIEL-build-1-0.json` (Datei mit `"vorschau": [ … ]`). Jeder Passivpunkt mit `id` + `en` = Name **für diese Klasse**, `punkt` aufsteigend; Aszendenz mit `id` + `en`, an Wahl-Punkten `wahl` (`effect` bzw. `id` der Option, `en` optional); `gemmen` je Abschnitt mit `akt`, `ab`, `gruppen` (Gemme, Unterstützungen, `geist: true`), `hauptskill: true` beim Wechsel; `kennzeichen` (`vorschau`, `community-favorit`), `staerken`, `schwaechen`, `diff`.
- Prüfen: `node builds-1-0-import.cjs <datei.json>` – jeder Punkt Nummer UND Name gegen den 1.0-Baum, Klassen-Varianten, Wahl, erreichbar vom Start, Gemmen (in 1.0 entfernt = Fehler, noch unbekannt = Hinweis). Bei Fehlern wird nichts geschrieben.
- Übernehmen: `node builds-1-0-import.cjs <datei.json> --schreiben` (gleicher slug wird ersetzt, andere bleiben). Test ohne Netz: `node builds-1-0-import.test.cjs`.

## Launch-Abend: neue Gebiete in wenigen Minuten nachtragen (2.1.43)

1. Loyd schickt `Dokumente\loyd.gg\gebiete-gesammelt.json` (die App sammelt jedes Gebiet selbst) **oder** einen Ausschnitt seiner Client.txt. Gelesen werden nur Gebietszeilen (`Generating level … area …`, `[SCENE] Set Source […]`) – kein Chat, keine Namen.
2. `node gebiete-aus-log.cjs <datei> --aus neue-gebiete.json` → Liste aller Gebiete, die noch nicht in der Route stehen: Reihenfolge, Nummer, Akt, Stufe, Name aus dem Spiel. Gebiete ohne erkennbaren Akt stehen extra (Zeilen für `patterns.json` `areaActs`).
3. **Ohne App-Update:** loyd.gg ergänzt `route.json` (die App lädt sie neu) und legt bei Bedarf `data/poe2/patterns.json` mit `areaActs` bzw. geänderten Zeilen-Mustern ab – ab 2.1.43 lädt die App auch die (`poe2-patterns-loydgg.json`; unvollständige Dateien werden nie benutzt).
4. **Mit Test-EXE:** dieselben Einträge in `src/data/poe2/route.json` / `patterns.json`, beide Testsätze, Test-EXE bauen. Test ohne Netz: `node gebiete-aus-log.test.cjs`.
5. Unbekannte Gebiete stören bis dahin nicht: die App zeigt sie als unbekannt, Uhr, Build-Weg und Gemmen-Plan laufen weiter (Stresstest `launch_day_lines_never_break_the_app`).
