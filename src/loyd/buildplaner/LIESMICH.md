# Build-Dateien für den Build-Planer im Spiel (`.build`)

Seit 2.1.39. Knopf „🎮 Im Spiel anzeigen“ im Kasten „Dein Build“ schreibt den gewählten Build als
`loydgg-<build>.build` nach `Dokumente\My Games\Path of Exile 2\BuildPlanner` (`src-tauri/src/loyd/poe2/buildfile.rs`).
Im Spiel: Passivbaum (P) → blaues Symbol oben links → „loyd.gg – …“.

Regeln (Tests `buildfile::tests`): nur nach Klick; nur eigene Dateinamen `loydgg-*.build`; eine Datei dieses Namens,
die nicht von uns ist (`"author": "loyd.gg"` fehlt), wird nie überschrieben; der Ordner `BuildPlanner` wird nur angelegt,
wenn er fehlt und der Spielordner `Path of Exile 2` da ist. Download derselben Datei (für loyd.gg später):
`GET http://127.0.0.1:<port>/poe2/buildfile.build?slug=<build>`.

## Format
GGGs Entwickler-Doku, „Build File Format“, **„Version: 1 (Experimental)“** (`https://www.pathofexile.com/developer/docs/game`,
Anker `#buildplanner`; Stand 08.12.2026). Ein `Build`-Objekt: `name` (Pflicht), `author`, `link`, `description`,
`ascendancy` (z. B. `Witch1`), `passives` (Texte/Objekte mit `id` = PassiveSkills-Id wie `ailments38`,
`additional_text` mit Markup `<b>{…}`), `skills` (`id` = Metadaten-Pfad `Metadata/Items/Gems/SkillGem…`,
`level_interval` `[ab, 100]`, `support_skills`), `inventory_slots` (nicht genutzt). Die Spieldaten schreiben manche Pfade
mit `Metadata/Items/Gem/` (Einzahl) – so auch GGGs Beispiel; beides ist echt.

## IDs erzeugen (`src/data/poe2/build-ids.json`) – zum Launch 11.12. neu
1. Doku öffnen: steht dort noch „Version: 1“? Felder gleich? Sonst `buildfile.rs` und `FORMAT` anpassen.
2. Spieldaten des neuen Stands von Path of Building PoE2 holen: `src/TreeData/<Stand>/tree.json` und `src/Data/Gems.lua`.
3. Erst `passivbaum.json` (siehe `../passivbaum/LIESMICH.md`) und `builds.json` auf 1.0 bringen, dann
   `node make-ids.cjs tree.json Gems.lua ../../data/poe2/builds.json ../../data/poe2/passivbaum.json ../../data/poe2/build-ids.json "1.0 (Spieldaten vom <Datum>)"`.
   Fertigkeiten, die builds.json anders nennt als das Spiel (z. B. „Spectre“ = „Bind Spectre“, „Skeletal Warrior“
   ohne Übersetzung), stehen in `src/data/poe2/gemmen-namen.json`; das Skript nutzt sie. Meldet es „missing“, dort
   ergänzen (offizieller Name DE/EN/FR aus GGGs Handelslisten, `spieldaten` = Name in Gems.lua).
4. Tests: `cargo test --lib --no-default-features --features desktop buildfile`.

## Gemmen wie bei loyd.gg (seit 2.2.0)
Die Fertigkeiten (`skills`) entstehen wie in loyd.gg's `scripts/poe2-builddateien.mjs` (`buildfile.rs`, `skills_of`):
die Gemmen-Abschnitte (`gruppen`, „ab Stufe X“) werden zu Stufen-Spannen, jede Unterstützung steckt je Abschnitt nur
einmal (die erste Fertigkeit behält sie), Meta-Gemmen fehlen (GGG: noch nicht unterstützt). Anlass: 2.1.53 schrieb
Unterstützungen doppelt (z. B. arc-stormweaver: Entfesseln und Zenit ab Stufe 6), das Spiel meldete „Fehler“.
Abgleich mit loyd.gg am 18.12.2026: 81 von 84 Dateien gleich; Unterschied nur lightning-arrow-deadeye – die App hat
„Bestie zähmen“ (loyd.gg findet „Companion“ nicht). Die Passivpunkte sind in der App der ganze Weg (loyd.gg: nur
die benannten Abschnitte).

Prüfen gegen die Spieldaten selbst:
1. `LOYD_BUILD_OUT=<ordner> cargo test --lib --no-default-features --features desktop,loyd-net write_all_build_files -- --ignored`
2. GGGs `data.json` (github.com/grindinggear/poe2-skilltree-export, main) und PoBs `src/Data/Gems.lua` (dev) holen.
3. `node src/loyd/buildplaner/pruefe-builddateien.mjs <ordner> data.json Gems.lua` – keine Gemme doppelt, alle IDs da.

## Aszendenz-Punkte (seit 2.2.0)
GGGs eigenes Beispiel in der Doku führt Aszendenz-Punkte in `passives` („AscendancyWarrior1Small3“,
„AscendancyWarrior1Notable4“). Die App schreibt je Prüfung den Weg vom Startpunkt zum Punkt des Builds (kleine Punkte
dazwischen inklusive), höchstens 8 Punkte. Baum aus GGGs Export: `node make-aszendenz.mjs data.json ../../data/poe2/aszendenz-baum.json`.
Nennen Build-Daten mehr als 8 Punkte (boneshatter-titan, shield-wall-warbringer, volcano-oracle, duelist-knight-1-0,
shadow-infiltrator-1-0 am 18.12.2026), fallen die späteren weg.
