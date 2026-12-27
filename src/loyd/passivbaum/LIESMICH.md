# Passivbaum-Datei (`src/data/poe2/passivbaum.json`) erzeugen

Seit 2.1.38. Die App benennt Passivpunkte nach Spiel-ID und Klasse und rechnet den ganzen Weg selbst
(`src-tauri/src/loyd/poe2/baum.rs`). Mit jedem neuen Passivbaum (z. B. 1.0) neu erzeugen:

1. `tree.json` des Spielstands von Path of Building PoE2 holen
   (`https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/dev/src/TreeData/<Stand>/tree.json`).
2. `node analyse.cjs tree.json ../../data/poe2/builds.json report.json` – vergleicht die Builds mit dem Baum
   (falsche Namen, fehlende Knoten) und schreibt die Namen der Wege nach `report.json`.
3. Namensliste aus `report.json` (Wege + Aszendenz) als JSON-Liste speichern, dann
   `node names.mjs namen.json namen-i18n.json` – holt die offiziellen deutschen und französischen Namen
   (poe2db.tw, mit Pause zwischen den Abrufen; ~1,5 s je Name).
4. `node make-baum.cjs tree.json namen-i18n.json ../../data/poe2/passivbaum.json`.
5. Tests: `cargo test --lib --no-default-features --features desktop baum builds`.

Gemmen-Namen: gegen GGGs Handelslisten (`/api/trade2/data/items`, www/de/fr) geprüft; Korrekturen in
`builds.rs` (`official_gem`).

## Seit 2.4.0: aus den Daten von loyd.gg

Der Baum 1.0.1 kommt nicht mehr aus `tree.json`, sondern aus `data/poe2/baum.json` von loyd.gg:
`aus-loyd-gg.mjs` schreibt daraus Baum, Texte, Kennungen und Aszendenz-Baum (Aufruf steht oben in der Datei).

Bei jedem neuen Baum prüfen:
- Kennungen, die jetzt etwas anderes bedeuten (`baum-umzug.json`; bei 1.0.1: „Prosperos Pakt“ 27417 → 9609).
- Belohnungen aus der Kampagne (`quest`) zählen nie als gesetzte Punkte.
- Wege, die sich ändern: alten Weg nach `wege-<Stand>.json`, siehe `src-tauri/src/loyd/poe2/waymove.rs`.
