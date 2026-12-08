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
