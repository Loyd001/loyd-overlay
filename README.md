# loyd.gg Overlay

> **Basiert auf [A2Tools DPS Meter](https://github.com/taengu/A2Tools-DPS-Meter) von taengu**
> und Mitwirkenden, Lizenz GPL-3.0-or-later. loyd.gg Overlay begann als Fork davon und ist seit
> Version 2.2.0 eine reine App für Path of Exile 2 von [loyd.gg](https://loyd.gg). Der AION-2-Teil
> (DPS-Meter, Paketmitschnitt, Parser) ist entfernt; sein letzter Stand liegt im Zweig
> [`aion-archiv`](https://github.com/Loyd001/loyd-overlay/tree/aion-archiv) (Tag `aion-final-2.1.54c`).
> Alle Änderungen an Dateien aus A2Tools: [PATCHES.md](PATCHES.md).
> Nicht von Grinding Gear Games und nicht von A2Tools herausgegeben oder unterstützt.

## Was die App kann

Begleiter für Path of Exile 2, als Overlay über dem Spiel:

- Kampagnen-Hilfe „Was jetzt?“: nächster Schritt, Boss-Tipps, Akt-Zeiten, Tode – aus der Logdatei des Spiels
  (`Client.txt`, nur lesen)
- Item-Check mit Preis von der offiziellen Handelsseite (Maus-Seitentaste oder Strg+C über einem Item)
- Build-Begleiter, Passivbaum, Beutefilter, Wegstein-Check, Such-Texte, Kaufanfragen als kleine Karte
- Texte auf Deutsch, Englisch und Französisch

Was die App nicht tut: Sie liest keinen Spielspeicher und nicht den Bildschirm, greift nicht ins Spiel ein und
braucht keine Administratorrechte. Npcap wird nicht gebraucht.

## Installation

Das Setup `loyd-overlay_<version>_x64-setup.exe` von den
[Releases](https://github.com/Loyd001/loyd-overlay/releases) herunterladen und starten (nur für dich, keine
Windows-Abfrage). Oder aus dem Microsoft Store. Updates kommen von selbst.

## Selbst bauen

Braucht Rust (stable), Node 18+ und Windows.

```
npm install
npm run tauri dev
npm run build:loyd
```

Tests: `cd src-tauri` und `cargo test --lib`.

## Lizenz

[GPL-3.0-or-later](LICENSE). Quellcode: <https://github.com/Loyd001/loyd-overlay>.

### Herkunft

- [A2Tools DPS Meter](https://github.com/taengu/A2Tools-DPS-Meter) von taengu und Mitwirkenden (GPL-3.0):
  Grundlage der App (Einstellungsdatei, Log, Fenster- und Tasten-Helfer sind von dort).
- Bis 2.1.54 enthielt die App außerdem Parser- und Speicher-Korrekturen aus
  [Daevalog](https://github.com/Seralth/Daevalog), Seralths GPL-3.0-Fork des Meters.

### Schriften

- Cormorant Garamond: SIL Open Font License 1.1, [src/loyd/fonts/LICENSE-CormorantGaramond.txt](src/loyd/fonts/LICENSE-CormorantGaramond.txt)
