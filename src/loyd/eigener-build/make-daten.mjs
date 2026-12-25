// loyd-overlay: makes src/data/poe2/eigener-build.json from loyd.gg's own import data (media/poe2-pob/daten.json, read only).
// Part of loyd-overlay. Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.
import { readFileSync, writeFileSync } from "node:fs";
const [, , from, to] = process.argv;
const d = JSON.parse(readFileSync(from, "utf8"));
const gem = {};
for (const [id, g] of Object.entries(d.gem)) {
  // [en, slug, de, fr, from level, kind, meta, from the tree/no gem]: only what is a gem with a name in the game.
  if (!g[0] || /\{0\}/.test(g[0]) || (!g[1] && !g[7])) continue;
  gem[id] = [g[0], g[2] === g[0] ? 0 : g[2], g[3] === g[0] ? 0 : g[3], g[4] || 0, g[5], g[6] ? 1 : 0, g[7] || 0];
}
const alt = {};
for (const [v, a] of Object.entries(d.alt || {})) alt[v] = [...new Set([...Object.keys(a.namen).map(Number), ...a.anders])].sort((x, y) => x - y);
const out = { format: "loyd-poe2-eigener-build", version: 1, stand: d.stand,
  hinweis: "gem: Spiel-ID → [englisch, deutsch (0: gleich), französisch (0: gleich), ab Stufe, Art (s Fertigkeit, w Wille, u Unterstützung …), Meta-Gemme, 1/2: keine Gemme zum Schneiden]. alt: Passivpunkte, die es im alten Baum gab und die in 1.0 anders sind. Aus loyd.gg media/poe2-pob/daten.json (Spieldaten).", gem, alt };
writeFileSync(to, JSON.stringify(out).replace(/("Metadata)/g, "\n$1") + "\n");
console.log(Object.keys(gem).length, "Gemmen;", Object.entries(alt).map(([v, a]) => v + ": " + a.length));
