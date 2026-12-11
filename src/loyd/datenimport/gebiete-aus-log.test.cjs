// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
// 2.1.43: gebiete-aus-log.cjs, no network:  node gebiete-aus-log.test.cjs
const assert = require("assert");
const { run } = require("./gebiete-aus-log.cjs");
const patterns = require("../../data/poe2/patterns.json");
const route = { acts: [{ areas: [{ id: "G1_1" }] }] };
const log = [
  "2026/12/11 20:00:00 1 a [INFO Client 1] Generating level 1 area \"G1_1\" with seed 1",
  "2026/12/11 20:01:00 1 a [INFO Client 1] #Jemand: Generating level 9 area \"G9_9\" with seed 1",
  "2026/12/11 20:02:00 1 a [INFO Client 1] : Lyra (Hexe) hat Stufe 50 erreicht.",
  "2026/12/11 20:03:00 1 a [INFO Client 1] Generating level 50 area \"G5_2\" with seed 2",
  "2026/12/11 20:03:01 1 a [INFO Client 1] [SCENE] Set Source [Die Hafenstadt]",
  "2026/12/11 20:04:00 1 a [INFO Client 1] Generating level 52 area \"Oriath_Docks\" with seed 3",
  "2026/12/11 20:05:00 1 a [INFO Client 1] Generating level 52 area \"HideoutKarui\" with seed 3",
  "2026/12/11 20:06:00 1 a [INFO Client 1] Generating level 65 area \"MapCanyon\" with seed 3",
].join("\r\n");
const r = run(log, route, patterns);
// Chat ("#Jemand: Generating …") is never an area; hideouts and maps are no route areas.
assert.deepStrictEqual(r.neu.map((x) => [x.id, x.akt, x.stufe, x.namen.join("/")]),
  [["G5_2", 5, 50, "Die Hafenstadt"], ["Oriath_Docks", null, 52, ""]]);
assert.deepStrictEqual(r.areaActs, { Oriath_Docks: "?" }, "an id without an act: a line for patterns.json");
console.log("gebiete-aus-log.test.cjs: OK");
