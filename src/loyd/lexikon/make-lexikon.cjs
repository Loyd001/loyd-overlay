// loyd.gg Overlay – which loyd.gg page explains an item (2.1.47, "Mehr Infos" in the item check).
// node make-lexikon.cjs <loyd.gg data/poe2 folder> <out lexikon-links.json> [loyd.gg js/routes.js]
// From loyd.gg's own lexicon (uniques.json, gemmen.json) only the names (DE/EN/FR) and the page's slug:
// /poe2/uniques/<slug>, /poe2/gemmen/<slug>. Never another wiki.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
const fs = require("fs");
const path = require("path");
const [dir, out, routes] = process.argv.slice(2);
const read = (f) => JSON.parse(fs.readFileSync(path.join(dir, f), "utf8"));
const map = (list) => {
  const m = {};
  for (const x of list) {
    if (!x.slug) continue;
    for (const n of [x.en, ...(x.name ? Object.values(x.name) : [])]) {
      if (typeof n === "string" && n.trim()) m[n.trim().toLowerCase()] ||= x.slug;
    }
  }
  return Object.fromEntries(Object.keys(m).sort().map((k) => [k, m[k]]));
};
const u = read("uniques.json"), g = read("gemmen.json");
const doc = {
  format: "loyd-poe2-lexikon-links",
  version: 1,
  stand: [u.stand, g.stand].filter(Boolean).join(" / "),
  quelle: "loyd.gg data/poe2/uniques.json, gemmen.json – nur Namen und die Kennung der Seite",
  uniques: map(u.uniques),
  gemmen: map(g.gemmen),
  // The Ascendancy pages loyd.gg has (/poe2/klassen/<class>/<ascendancy>), from its routes.
  aszendenzen: routes ? [...fs.readFileSync(routes, "utf8").match(/const ASCS = \{([^}]*)\}/)[1].matchAll(/'([a-z-]+\/[a-z-]+)':/g)].map((x) => x[1]).sort() : [],
};
fs.writeFileSync(out, JSON.stringify(doc) + "\n");
console.log(`uniques ${Object.keys(doc.uniques).length}, gemmen ${Object.keys(doc.gemmen).length}, ${fs.statSync(out).size} bytes`);
