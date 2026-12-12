// loyd.gg Overlay – IDs für den .build-Export (Build-Planer im Spiel, 2.1.39).
// node make-ids.cjs <tree.json> <Gems.lua> <builds.json> <passivbaum.json> <build-ids.json> [stand]
// Aus den Spieldaten (Path of Building PoE2: TreeData/<Stand>/tree.json, Data/Gems.lua) nur die IDs,
// die GGGs Build-Dateien verlangen: Passivpunkt → stringId, Aszendenz → internalId, Gemme → gameId.
// Nur für Punkte unseres Passivbaums und Gemmen unserer Builds. Anleitung: LIESMICH.md.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
const fs = require("fs");
const [treeFile, luaFile, buildsFile, baumFile, out, stand] = process.argv.slice(2);
const tree = JSON.parse(fs.readFileSync(treeFile, "utf8"));
const baum = JSON.parse(fs.readFileSync(baumFile, "utf8"));
const passives = {};
for (const id of Object.keys(baum.knoten)) {
  const n = tree.nodes[id];
  if (n && n.stringId) passives[id] = n.stringId;
}
const asc = {};
for (const c of tree.classes || []) for (const a of c.ascendancies || []) if (a.internalId) asc[a.name || a.id] = a.internalId;
const src = fs.readFileSync(luaFile, "utf8");
const gemIds = { G: {}, S: {} };
const re = /\n\t\["[^"]+"\] = \{([\s\S]*?)\n\t\},/g;
let m;
while ((m = re.exec(src))) {
  const b = m[1];
  const name = (b.match(/\n\t\tname = "([^"]+)"/) || [])[1];
  const id = (b.match(/\n\t\tgameId = "([^"]+)"/) || [])[1];
  if (!name || !id) continue;
  const tags = (b.match(/\n\t\ttags = \{([\s\S]*?)\n\t\t\}/) || [])[1] || "";
  const k = /\bsupport = true/.test(tags) ? "S" : "G";
  if (!(name in gemIds[k])) gemIds[k][name] = id;
}
const builds = JSON.parse(fs.readFileSync(buildsFile, "utf8")).builds;
// 2.1.46: also our 1.0 previews (build-1-0.json beside builds.json), and the names 1.0 gives:
// the patch notes' renames (gemmen-1-0.json) and a tier I written with or without " I" ("Pin I" → "Pin").
const pathM = require("path");
const v10F = pathM.join(pathM.dirname(buildsFile), "build-1-0.json");
if (fs.existsSync(v10F)) builds.push(...(JSON.parse(fs.readFileSync(v10F, "utf8")).vorschau || []));
const g10F = pathM.join(__dirname, "../../data/poe2/gemmen-1-0.json");
const REN = fs.existsSync(g10F) ? (JSON.parse(fs.readFileSync(g10F, "utf8")).umbenannt || {}) : {};
const alts = (n) => [n, REN[n], / I$/.test(n) ? n.replace(/ I$/, "") : n + " I"].filter(Boolean);
// 2.1.39: names builds.json gives otherwise than the game (gemmen-namen.json, as builds.rs reads them).
const N = JSON.parse(fs.readFileSync(require("path").join(__dirname, "../../data/poe2/gemmen-namen.json"), "utf8")).namen;
const off = (e) => (e && N[e] ? N[e].en : e);
const inData = (k, e) => alts((N[e] && N[e].spieldaten) || off(e)).map((x) => gemIds[k][x]).find(Boolean);
const gems = {}, supports = {}, missing = [];
for (const b of builds) for (const s of b.gemmen || []) for (const n of s.neu || []) {
  if (n.art === "gemme") {
    const e = n.gemme && n.gemme.en;
    if (e && !n.gemme.basic) (inData("G", e) ? (gems[off(e)] = inData("G", e)) : missing.push(e));
  } else {
    const e = n.unterstuetzung && n.unterstuetzung.en;
    if (e) (inData("S", e) ? (supports[off(e)] = inData("S", e)) : inData("G", e) ? (gems[off(e)] = inData("G", e)) : missing.push(e));
    const g = n.gemme && n.gemme.en;
    if (g && inData("G", g)) gems[off(g)] = inData("G", g);
  }
}
const sort = (o) => Object.fromEntries(Object.entries(o).sort(([a], [b]) => (a < b ? -1 : 1)));
fs.writeFileSync(out, JSON.stringify({
  format: "loyd-poe2-build-ids", version: 1, stand: stand || "0.5",
  hinweis: "IDs für GGGs Build-Dateien (Build-Planer im Spiel, Format „Version 1 (Experimental)“): Passivpunkt (Zahl wie in passivbaum.json) → stringId, Aszendenz (englischer Name) → internalId, Gemme (englischer Name) → gameId. Aus den Spieldaten (Path of Building PoE2), erzeugt mit src/loyd/buildplaner/make-ids.cjs.",
  aszendenz: sort(asc), passive: passives, gemmen: sort(gems), unterstuetzungen: sort(supports),
}) + "\n");
console.log("passives", Object.keys(passives).length, "of", Object.keys(baum.knoten).length, "asc", Object.keys(asc).length,
  "gems", Object.keys(gems).length, "supports", Object.keys(supports).length, "missing:", [...new Set(missing)].join(", ") || "-");
