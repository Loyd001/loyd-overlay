// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.41: the areas of acts 5 and 6 as the game names them – from what the app saw while you
// played (its poe2-areas.json: area id, level, the names the log gave, the act). Nothing is read
// from the game but its own log, as always. The list is the start for route.json (loyd.gg) –
// the steps, rewards and bosses come from facts, never from here.
//
//   node gebiete-1-0.cjs <poe2-areas.json> [akt56-gebiete.json]
// The file is in the app's data folder (%APPDATA%\gg.loyd.overlay.test\ for the test version);
// it is only read.
const fs = require("fs");

function areas(collected, route) {
  const known = new Set();
  for (const a of (route && route.acts) || []) for (const x of a.areas || []) known.add(x.id);
  const act = (x) => {
    if (x.akt) return x.akt;
    const m = /^(?:C_)?G(\d+)_|^x(\d+)_/i.exec(x.id || "");
    return m ? +(m[1] || m[2]) : null;
  };
  return (collected.areas || [])
    .filter((x) => x.id && !/hideout|^Map/i.test(x.id))
    .map((x) => ({ id: x.id, akt: act(x), stufe: x.stufe, namen: x.namen || [], zuerst: x.zuerst, reihenfolge: x.reihenfolge, inRoute: known.has(x.id) }))
    .filter((x) => !x.inRoute && (x.akt == null || x.akt >= 5))
    .sort((a, b) => (a.reihenfolge || 0) - (b.reihenfolge || 0));
}

module.exports = { areas };

if (require.main === module) {
  const [inF, outF] = process.argv.slice(2);
  if (!inF) {
    console.error("node gebiete-1-0.cjs <poe2-areas.json> [akt56-gebiete.json]");
    process.exit(2);
  }
  const route = JSON.parse(fs.readFileSync(require("path").join(__dirname, "..", "..", "data", "poe2", "route.json"), "utf8"));
  const list = areas(JSON.parse(fs.readFileSync(inF, "utf8")), route);
  const out = outF || "akt56-gebiete.json";
  fs.writeFileSync(out, JSON.stringify({ hinweis: "Gebiete, die das Spiel-Log zeigte und die route.json noch nicht kennt (Akt 5–6 oder unbekannt). Für route.json/loyd.gg – Schritte nur aus Fakten.", gebiete: list }, null, 1) + "\n");
  console.log(`${list.length} Gebiete → ${out}`);
  for (const a of list) console.log(`  Akt ${a.akt ?? "?"}  ${a.id}  Stufe ${a.stufe ?? "?"}  ${a.namen.join(" / ")}`);
}
