#!/usr/bin/env node
// 2.2.0: the Ascendancy trees from GGG's passive tree export, for the Build Planner files
// (buildfile.rs): every Ascendancy's start and nodes with their game ids and links. GGG's own
// example file lists Ascendancy points in `passives` ("AscendancyWarrior1Small3",
// "AscendancyWarrior1Notable4"; pathofexile.com/developer/docs/game, Build Planner).
//
//   node src/loyd/buildplaner/make-aszendenz.mjs <data.json> src/data/poe2/aszendenz-baum.json
//
// <data.json>: github.com/grindinggear/poe2-skilltree-export (branch main).
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

import { readFileSync, writeFileSync } from "node:fs";

const [src, out] = process.argv.slice(2);
if (!out) {
  console.error("node make-aszendenz.mjs <data.json> <aszendenz-baum.json>");
  process.exit(2);
}
const data = JSON.parse(readFileSync(src, "utf8"));
const baum = {};
for (const [key, n] of Object.entries(data.nodes)) {
  if (!n.ascendancyId) continue;
  const a = (baum[n.ascendancyId] ||= { start: null, knoten: {} });
  if (n.isAscendancyStart) a.start = key;
  const links = [...(n.out || []), ...(n.in || [])].map(String).filter((k) => data.nodes[k]?.ascendancyId === n.ascendancyId);
  // Umbau 2 (Loyd: „das Spiel lässt im Aszendenz-Kreis keinen Weg leuchten“): where each point sits, for the
  // overlay's small sketch of the circle (GGG's own coordinates, rounded).
  a.knoten[key] = { id: n.id, name: n.name, links: [...new Set(links)].sort(), xy: [Math.round(n.x), Math.round(n.y)] };
}
for (const [asc, a] of Object.entries(baum)) if (!a.start) throw new Error(`${asc}: kein Startpunkt`);
const sorted = Object.fromEntries(Object.keys(baum).sort().map((k) => [k, baum[k]]));
writeFileSync(out, JSON.stringify({
  format: "loyd-overlay aszendenz-baum",
  quelle: "GGG poe2-skilltree-export (data.json, main)",
  stand: new Date().toISOString().slice(0, 10),
  baum: sorted,
}) + "\n");
console.log(`${Object.keys(sorted).length} Aszendenzen, ${Object.values(sorted).reduce((s, a) => s + Object.keys(a.knoten).length, 0)} Punkte → ${out}`);
