// loyd.gg Overlay – Gemmen-Stufen für die Gemmenschneiden-Hilfe (2.1.39).
// node make-gemmen.cjs <Gems.lua> <builds.json> <gemmen-stufen.json>
// Liest aus den Spieldaten (Path of Building PoE2, src/Data/Gems.lua) nur Name, Stufe (Tier)
// und Art (Fertigkeit, Unterstützung, Wille) der Gemmen, die unsere Builds nutzen.
// Empfehlungen kommen nie von hier, nur aus builds.json. Anleitung: LIESMICH.md.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.
const fs = require("fs");
const [lua, buildsFile, out, stand] = process.argv.slice(2);
const src = fs.readFileSync(lua, "utf8");
// One entry: name = "...", tags = { ... }, Tier = n
const gems = {};
// 2.2.0l (Loyd: „Skelett-Scharfschütze“ stand als „nicht schneidbar“): as in Lua, a key that comes twice counts with its
// LAST entry („Skeletal Sniper“ first Tier 0, then the valid Tier 1; „Elemental Penetration“ 0, then 2). Before, the
// lowest Tier of a name won. Then per name the first key counts – the same rule as loyd.gg (poe2-gemmen-erhaeltlich.mjs).
const re = /\n\t\["([^"]+)"\] = \{([\s\S]*?)\n\t\},/g;
const byKey = new Map();
let m;
while ((m = re.exec(src))) {
  byKey.set(m[1], m[2]);
}
for (const body of byKey.values()) {
  const name = (body.match(/\n\t\tname = "([^"]+)"/) || [])[1];
  const tier = (body.match(/\n\t\tTier = (\d+)/) || [])[1];
  if (!name || tier === undefined) continue;
  const tags = (body.match(/\n\t\ttags = \{([\s\S]*?)\n\t\t\}/) || [])[1] || "";
  const support = /\bsupport = true/.test(tags);
  const spirit = /\bpersistent = true/.test(tags) || /\bbuff = true/.test(tags) && /\bpersistent/.test(tags);
  const kind = support ? "support" : spirit ? "spirit" : "skill";
  // The same name can be a skill and a support ("Unleash"): kept apart.
  const key = (support ? "S:" : "G:") + name;
  if (!(key in gems)) gems[key] = { tier: +tier, kind };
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
const dataName = {};
for (const e in N) if (N[e].spieldaten) dataName[N[e].en] = N[e].spieldaten;
const used = new Set();
for (const b of builds) for (const s of b.gemmen || []) {
  for (const g of s.gruppen || []) {
    if (g.gemme && !g.gemme.basic && g.gemme.en) used.add("G:" + off(g.gemme.en));
    for (const u of g.unterstuetzungen || []) if (u.en) used.add("S:" + off(u.en));
  }
  for (const n of s.neu || []) {
    // As the app reads it (builds.rs): "art" "gemme" is a skill, anything else a support.
    if (n.art === "gemme") { if (n.gemme && n.gemme.en && !n.gemme.basic) used.add("G:" + off(n.gemme.en)); }
    else if (n.unterstuetzung && n.unterstuetzung.en) used.add("S:" + off(n.unterstuetzung.en));
  }
}
const list = {}, sup = {}, missing = [];
for (const k of [...used].sort()) {
  const n = k.slice(2);
  if (dataName[n] && !gems[k] && gems[k.slice(0, 2) + dataName[n]]) gems[k] = gems[k.slice(0, 2) + dataName[n]];
  // A skill the build lists as another skill's support (a warcry, a curse): a skill.
  if (!gems[k] && k.startsWith("S:") && gems["G:" + n]) { list[n] = gems["G:" + n]; continue; }
  if (!gems[k]) { const a = alts(dataName[n] || n).map((x) => k.slice(0, 2) + x).find((x) => gems[x]); if (a) gems[k] = gems[a]; }
  if (!gems[k] && k.startsWith("S:")) { const a = alts(n).map((x) => "G:" + x).find((x) => gems[x]); if (a) { list[n] = gems[a]; continue; } }
  if (!gems[k]) { missing.push(n); continue; }
  (k.startsWith("S:") ? sup : list)[n] = gems[k];
}
fs.writeFileSync(out, JSON.stringify({
  format: "loyd-poe2-gemmen", version: 1, stand: stand || "0.5",
  hinweis: "Stufe (tier) und Art je Gemme aus den Spieldaten (Path of Building PoE2, Data/Gems.lua). Nur Gemmen, die unsere Builds nutzen. Erzeugt mit src/loyd/gemmen/make-gemmen.cjs – zum Launch nur neu erzeugen, siehe LIESMICH.md.",
  gemmen: list,
  unterstuetzungen: sup,
}, null, 1) + "\n");
console.log("gems in data:", Object.keys(gems).length, "used:", used.size, "found:", Object.keys(list).length + Object.keys(sup).length, "missing:", missing.length ? missing.join(", ") : "-");
