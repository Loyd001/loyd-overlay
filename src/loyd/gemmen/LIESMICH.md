# Gemmen-Stufen (`src/data/poe2/gemmen-stufen.json`) erzeugen

Seit 2.1.39. Die Gemmenschneiden-Hilfe (`src-tauri/src/loyd/poe2/cut.rs`) sagt beim Item-Check (Strg+C auf eine
ungeschliffene Gemme), was man daraus für den gewählten Build schneidet. **Was** geschnitten wird, kommt nur aus
unseren Build-Daten (`builds.json` → `gemmen` → `neu`, in der Reihenfolge des Builds). Aus den Spieldaten kommen nur
Tatsachen: die **Stufe** (Tier) jeder Gemme und ob sie Fertigkeit, Unterstützung oder Willens-Gemme ist.

Mit 1.0 (11.12.) ändern sich Stufen und Gemmen – dann **nur diese Datei** neu erzeugen, kein Code:

1. `Gems.lua` des neuen Spielstands von Path of Building PoE2 holen
   (`https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/dev/src/Data/Gems.lua`;
   enthält die Spieldaten: Name, `Tier`, Tags).
2. Erst `builds.json` auf den 1.0-Stand bringen (loyd.gg), dann
   `node make-gemmen.cjs Gems.lua ../../data/poe2/builds.json ../../data/poe2/gemmen-stufen.json "1.0 (Spieldaten vom <Datum>)"`.
   Fertigkeiten, die builds.json anders nennt als das Spiel (z. B. „Spectre“ = „Bind Spectre“, „Skeletal Warrior“
   ohne Übersetzung), stehen in `src/data/poe2/gemmen-namen.json`; das Skript nutzt sie. Meldet es „missing“, dort
   ergänzen (offizieller Name DE/EN/FR aus GGGs Handelslisten, `spieldaten` = Name in Gems.lua).
   Das Skript nimmt nur Gemmen, die unsere Builds nutzen, und meldet, welche es nicht findet (umbenannt?).
3. Tests: `cargo test --lib --no-default-features --features desktop cut` (höchstens 4 Gemmen ohne Stufe erlaubt).

Regeln im Spiel (Stand 0.5, mit 1.0 prüfen): Eine ungeschliffene Fertigkeitsgemme Stufe N schneidet Fertigkeiten mit
Stufe ≤ N (die neue Gemme hat Stufe N; eine vorhandene Fertigkeit wird mit einer höheren Gemme stärker). Eine
ungeschliffene Unterstützungsgemme Stufe I–V schneidet Unterstützungen der Reihen I bis zu ihrer Stufe (wie im
Fenster „Gemmenschneiden“). Stufe 0 = kommt von einer Waffe/einem Gegenstand (nichts zu schneiden).
Die Erkennung der ungeschliffenen Gemme liest Gegenstandsklasse/Name („Uncut“, „Ungeschliffene“, „non taillée“) und
die Zeile „Level/Stufe/Niveau: N“ – den echten 1.0-Wortlaut einmal im Spiel prüfen (TEST-37).
