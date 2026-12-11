// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.43 (launch day): new areas from a piece of Loyd's Client.txt (or the app's
// Dokumente\loyd.gg\gebiete-gesammelt.json) in minutes. Only the area lines are read – "Generating
// level … area …" and "[SCENE] Set Source [...]" – never chat, names or anything else.
// Out: every area not in the route yet, in the order played, with level, the name the game
// wrote, its act (from the id; "?" when the id has no act – then a line for patterns.json
// `areaActs`, which loyd.gg can serve without an app update), as JSON and as a list.
//
//   node gebiete-aus-log.cjs <Client-Ausschnitt.txt | gebiete-gesammelt.json> [--route route.json] [--aus neue-gebiete.json]
const fs = require("fs");
const path = require("path");

const DATA = path.join(__dirname, "..", "..", "data", "poe2");
const AREA = /(?:^|\] )Generating level (\d+) area "([^"]*)"/;
const SCENE = /\] \[SCENE\] Set Source \[([^\]]*)\]/;

function actOf(id, patterns) {
  if (patterns.areaActs && patterns.areaActs[id] != null) return patterns.areaActs[id];
  for (const r of patterns.acts || []) {
    if (!id.startsWith(r.prefix)) continue;
    const m = /^(\d+)_/.exec(id.slice(r.prefix.length));
    if (m) return +m[1];
  }
  return null;
}

/** Areas from log lines (file order): id, level, names, first seen order. */
function fromLog(text) {
  const out = new Map();
  let last = null, order = 0;
  for (const line of text.split(/\r?\n/)) {
    const a = AREA.exec(line);
    if (a) {
      const id = a[2];
      if (!id) { last = null; continue; }
      if (!out.has(id)) out.set(id, { id, stufe: +a[1], namen: [], reihenfolge: ++order });
      last = out.get(id);
      continue;
    }
    const s = SCENE.exec(line);
    if (s && last && s[1] && !s[1].startsWith("(") && !last.namen.includes(s[1])) last.namen.push(s[1]);
  }
  return [...out.values()];
}

/** The app's collected file (areas.rs): the same fields. */
function fromCollected(doc) {
  return (doc.areas || doc.gebiete || []).map((x, i) => ({ id: x.id, stufe: x.stufe ?? x.level, namen: x.namen || x.names || [], reihenfolge: x.reihenfolge ?? i + 1 }));
}

function run(input, route, patterns) {
  const known = new Set();
  for (const a of (route && (route.acts || route.akte)) || []) for (const x of a.areas || a.gebiete || []) known.add(x.id);
  const list = (typeof input === "string" ? fromLog(input) : fromCollected(input))
    .filter((x) => x.id && !/hideout/i.test(x.id))
    .map((x) => ({ ...x, akt: actOf(x.id, patterns), inRoute: known.has(x.id), karte: /^Map/i.test(x.id) }));
  const neu = list.filter((x) => !x.inRoute && !x.karte);
  const ohneAkt = neu.filter((x) => x.akt == null);
  return { neu, ohneAkt, areaActs: Object.fromEntries(ohneAkt.map((x) => [x.id, "?"])) };
}

module.exports = { run, fromLog, actOf };

if (require.main === module) {
  const args = process.argv.slice(2);
  const file = args.find((a) => !a.startsWith("--"));
  if (!file) { console.error("node gebiete-aus-log.cjs <Client-Ausschnitt.txt | gebiete-gesammelt.json> [--route route.json] [--aus neue-gebiete.json]"); process.exit(2); }
  const opt = (k) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : null; };
  const text = fs.readFileSync(file, "utf8");
  let input = text;
  try { const j = JSON.parse(text); if (j && typeof j === "object") input = j; } catch {}
  const route = JSON.parse(fs.readFileSync(opt("--route") || path.join(DATA, "route.json"), "utf8"));
  const patterns = JSON.parse(fs.readFileSync(path.join(DATA, "patterns.json"), "utf8"));
  const r = run(input, route, patterns);
  console.log(`${r.neu.length} neue Gebiete (nicht in der Route):`);
  for (const x of r.neu) console.log(`  ${String(x.reihenfolge).padStart(3)}. ${x.id}  Akt ${x.akt ?? "?"}  Stufe ${x.stufe}  ${x.namen.join(" / ") || "(kein Name im Log)"}`);
  if (r.ohneAkt.length) console.log(`\nOhne Akt (Nummer passt zu keiner Regel) – Akt eintragen in patterns.json "areaActs":\n${JSON.stringify(r.areaActs, null, 1)}`);
  const aus = opt("--aus");
  if (aus) { fs.writeFileSync(aus, JSON.stringify(r, null, 1) + "\n"); console.log(`\n→ ${aus}`); }
}
