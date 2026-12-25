# Eigenes Build (2.4.0, Vorarbeit)

`src-tauri/src/loyd/poe2/buildcode.rs` liest einen eingefügten Build-Code oder den Text einer `.build`-Datei,
`ownbuild.rs` macht daraus einen Build wie aus `builds.json`. Noch ohne Oberfläche. Alles bleibt auf dem PC.

`src/data/poe2/eigener-build.json` (alle Gemmen nach Spiel-ID, geänderte Punkte des alten Baums) entsteht aus
loyd.ggs eigenen Import-Daten, nach jedem Datenstand neu:

    node src/loyd/eigener-build/make-daten.mjs <loyd-gg-projekt>/media/poe2-pob/daten.json src/data/poe2/eigener-build.json

Danach die Tests `buildcode` und `ownbuild`. Die Testcodes in `src-tauri/src/loyd/poe2/testdaten/buildcode/` sind aus
loyd.ggs Starter-Builds selbst erzeugt (dort `scripts/poe2-pob-testcodes.mjs`), keine Codes fremder Spieler.
