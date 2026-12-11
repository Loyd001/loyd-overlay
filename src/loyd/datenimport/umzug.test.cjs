// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.41: umzug.cjs checks every build point by id AND name (GGG's 1.0 export reused old ids for
// other points). No network:  node umzug.test.cjs   (exit 1 on a failure)
const assert = require("assert");
const { plan, markdown } = require("./umzug.cjs");

const k = (x, name) => [x, 0, 1, name, []];
const alt = { stand: "0.5", knoten: { 1: k(0, "Same"), 2: k(10, "Raw Power"), 3: k(20, "Wandering"), 4: k(30, "Distracting Presence"), 5: k(40, "Gone"), 6: k(50, "Set Point") }, optionen: { 2: { Witch: "Raw Destruction" } }, aszendenz: { 70: ["Blood Mage", "Gore Spike"] } };
const neu = { stand: "1.0", knoten: { 1: k(0, "Same"), 2: k(10, "Raw Power"), 30: k(25, "Wandering"), 4: k(30, "Momentum"), 6: k(50, "Something Else") }, optionen: { 2: { Witch: "Raw Destruction" } }, aszendenz: { 70: ["Blood Mage", "Sanguine Tides"] } };
const builds = { builds: [{ slug: "b", cls: "witch", asc: { en: "Blood Mage" },
  passivWeg: [{ knoten: [{ id: 1, en: "Same", punkt: 1 }, { id: 2, en: "Raw Power", punkt: 2 }, { id: 3, en: "Wandering", punkt: 3 }, { id: 4, en: "Distracting Presence", punkt: 4 }, { id: 5, en: "Gone", punkt: 5 }] }],
  passivSet: { knoten: [{ id: 6, en: "Set Point" }] },
  aszendenzWeg: [{ pruefung: 3, knoten: { id: 70, en: "Gore Spike" } }] }] };
const u = plan(alt, neu, builds);
const r = u.bericht.b;
assert.strictEqual(r.bleibt, 2, "same id + same name (also a class name) stays");
assert.deepStrictEqual(u.ids, { 3: "30" }, "same name under a new id: moved");
const missing = Object.fromEntries(r.fehlt.map((x) => [x.name, x.jetzt]));
assert.deepStrictEqual(missing, { "Distracting Presence": "Momentum", Gone: null }, "an id now used by ANOTHER point is missing, never taken over");
assert.strictEqual(u.ids["4"], undefined);
assert.deepStrictEqual(r.waffenset.map((x) => [x.art, x.name, x.jetzt]), [["fehlt", "Set Point", "Something Else"]], "weapon set points checked the same way");
assert.deepStrictEqual(r.aszendenzFehlt, ["Gore Spike"], "an Ascendancy id with another name is missing");
assert.ok(markdown(u).includes("FEHLT Punkt 4: Distracting Presence (alt 4, dort jetzt „Momentum“)"));
console.log("umzug.test.cjs: OK");
