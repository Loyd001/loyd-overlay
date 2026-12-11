// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.43: builds-1-0-import.cjs against the real 1.0 tree (passivbaum.json), no network.
//   node builds-1-0-import.test.cjs   (exit 1 on a failure)
const assert = require("assert");
const { run } = require("./builds-1-0-import.cjs");
const example = require("./BEISPIEL-build-1-0.json");

const clone = () => JSON.parse(JSON.stringify(example));
const errors = (doc) => Object.values(run(doc).result).flatMap((r) => r.fehler);

// The example as the chat delivers it: ok (Cyclone, Herald of Ash: only notes – no 1.0 gem data yet).
const good = run(clone());
assert.ok(good.ok, JSON.stringify(good.result, null, 1));
assert.ok(good.result["beispiel-waffenmeister-1-0"].hinweise.length <= 2);

const bad = (change, expect) => {
  const d = clone();
  change(d.vorschau[0]);
  const e = errors(d);
  assert.ok(e.some((x) => x.includes(expect)), `expected "${expect}" in ${JSON.stringify(e)}`);
};
// A reused id: the number is another point now – never taken over.
bad((b) => { b.passivWeg[0].knoten[0] = { id: 44765, en: "Distracting Presence", punkt: 1 }; }, "ist „Momentum“, nicht „Distracting Presence“");
// The base name where the class sees a variant.
bad((b) => { b.passivWeg[0].knoten[0].en = "Battle-hardened"; }, "heißt für Duelist „Untouchable“ (Klassen-Variante)");
// A point that does not exist.
bad((b) => { b.passivWeg[0].knoten[1].id = 999999; }, "gibt es im 1.0-Baum nicht");
// Ascendancy: another Ascendancy's point, a wrong name, a missing or unknown choice, an ambiguous one.
bad((b) => { b.aszendenzWeg[3].knoten = { id: 12799, en: "Reaper's Touch" }; }, "gehört nicht zu Master at Arms");
bad((b) => { b.aszendenzWeg[3].knoten.en = "Master of All"; }, "ist „Manifold Master“");
bad((b) => { delete b.aszendenzWeg[0].wahl; }, "Wahl fehlt");
bad((b) => { b.aszendenzWeg[0].wahl = { en: "Forge of the Many" }; }, "gibt es nicht");
bad((b) => { b.aszendenzWeg[0].wahl = { effect: 19007, en: "Tempest of the Snowy Peaks" }; }, "heißt „Forge of the Molten One“");
bad((b) => { b.aszendenzWeg[3].wahl = { effect: 1 }; }, "hat keine Wahl");
// Gems removed in 1.0, labels and difficulty.
bad((b) => { b.gemmen[0].gruppen[0].unterstuetzungen.push({ en: "Refutation" }); }, "in 1.0 entfernt");
bad((b) => { b.kennzeichen.push("bester-build"); }, "kennzeichen unbekannt");
bad((b) => { b.diff = "extrem"; }, "diff muss");
bad((b) => { b.gemmen[1].akt = 9; }, "akt muss 1–6");
// The same slug twice.
const twice = clone();
twice.vorschau.push(clone().vorschau[0]);
assert.ok(errors(twice).some((x) => x.includes("slug doppelt")));
console.log("builds-1-0-import.test.cjs: OK");
