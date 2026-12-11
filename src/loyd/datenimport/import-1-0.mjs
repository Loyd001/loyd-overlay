// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.41: the passive tree of Path of Exile 2 1.0 in ONE command, straight from GGG's own export
// (github.com/grindinggear/poe2-skilltree-export: each version is a commit on "main" named after
// it, e.g. "0.5.5"; the file is data.json). Steps:
//   1. Is there a newer version than ours (passivbaum.json `stand`)? No: says so, stops.
//   2. data.json of that version → tree.json (ggg-baum.cjs) → passivbaum.json (../passivbaum/make-baum.cjs,
//      German/French names kept from ours; missing ones listed in fehlende-namen.json).
//   3. Our builds' points: what stays, moved, missing (umzug.cjs) → baum-umzug.json + bericht.md.
//   4. The game ids for "Im Spiel anzeigen" (../buildplaner/make-ids.cjs) and, with --gemmen, the gem
//      tiers (../gemmen/make-gemmen.cjs) – gems need Path of Building's Gems.lua (GGG exports no gems).
//   5. Without --schreiben everything goes to the output folder only (look at bericht.md first).
//
//   node import-1-0.mjs                      newest version, into ./ausgabe-<version>/
//   node import-1-0.mjs --schreiben          and into src/data/poe2/ (then: cargo test)
//   node import-1-0.mjs --version 0.5.5      a given version
//   node import-1-0.mjs --gemmen             also the gem tiers / ids from Path of Building (dev)
//   node import-1-0.mjs --probelauf          the whole chain with 0.5.5: must give our files again
//                                            (exit 1 if not), plus a check of "umgezogen"/"fehlt"
import { readFileSync, writeFileSync, mkdirSync, existsSync, copyFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
import { execFileSync } from "node:child_process";

const require = createRequire(import.meta.url);
const HERE = dirname(fileURLToPath(import.meta.url));
const DATA = join(HERE, "..", "..", "data", "poe2");
const REPO = "grindinggear/poe2-skilltree-export";
const { convert } = require("./ggg-baum.cjs");
const { i18nFrom, missing } = require("./namen-aus-baum.cjs");
const { plan, markdown } = require("./umzug.cjs");

const args = process.argv.slice(2);
const flag = (f) => args.includes(f);
const opt = (f) => { const i = args.indexOf(f); return i >= 0 ? args[i + 1] : null; };
const UA = { "User-Agent": "loyd-overlay-datenimport", Accept: "application/vnd.github+json" };
const read = (f) => JSON.parse(readFileSync(f, "utf8"));
const vnum = (v) => String(v || "").split(/[^0-9]+/).filter(Boolean).map(Number);
const newer = (a, b) => { const x = vnum(a), y = vnum(b); for (let i = 0; i < Math.max(x.length, y.length); i++) { if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0); } return false; };

/** GGG's versions: the commits on main whose message is a version ("0.5.5", "1.0.0" …), newest first. */
async function versions() {
  const r = await fetch(`https://api.github.com/repos/${REPO}/commits?per_page=30`, { headers: UA });
  if (!r.ok) throw new Error(`GitHub ${r.status}`);
  return (await r.json())
    .map((c) => ({ sha: c.sha, version: (c.commit.message || "").split("\n")[0].trim(), date: c.commit.author && c.commit.author.date }))
    .filter((c) => /^\d+\.\d+/.test(c.version));
}

async function dataJson(sha) {
  const r = await fetch(`https://raw.githubusercontent.com/${REPO}/${sha}/data.json`, { headers: { "User-Agent": UA["User-Agent"] } });
  if (!r.ok) throw new Error(`data.json ${r.status}`);
  return await r.json();
}

async function gemsLua(out) {
  const r = await fetch("https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/dev/src/Data/Gems.lua", { headers: { "User-Agent": UA["User-Agent"] } });
  if (!r.ok) throw new Error(`Gems.lua ${r.status}`);
  writeFileSync(out, await r.text());
}

/** The whole chain for one version into `dir`; the files and the remap. */
async function run(v, dir, withGems) {
  mkdirSync(dir, { recursive: true });
  const g = await dataJson(v.sha);
  const tree = convert(g);
  const treeF = join(dir, "tree.json");
  writeFileSync(treeF, JSON.stringify(tree));
  const old = read(join(DATA, "passivbaum.json"));
  const i18n = i18nFrom(old);
  const i18nF = join(dir, "namen-i18n.json");
  writeFileSync(i18nF, JSON.stringify(i18n));
  writeFileSync(join(dir, "fehlende-namen.json"), JSON.stringify(missing(i18n, tree), null, 1));
  const baumF = join(dir, "passivbaum.json");
  const quelle = `GGG, github.com/${REPO} (data.json, Version ${v.version}, Commit ${v.sha.slice(0, 8)}); deutsche und französische Namen: poe2db.tw (Spieltexte), neue Namen mit ../passivbaum/names.mjs ergänzen.`;
  execFileSync("node", [join(HERE, "..", "passivbaum", "make-baum.cjs"), treeF, i18nF, baumF, v.version, quelle], { stdio: "inherit" });
  const builds = read(join(DATA, "builds.json"));
  // 2.1.41: our own first builds of the new classes (build-1-0.json, Launch-Vorschau) checked the same way.
  builds.builds = builds.builds.concat(read(join(DATA, "build-1-0.json")).vorschau || []);
  const u = plan(old, read(baumF), builds);
  writeFileSync(join(dir, "baum-umzug.json"), JSON.stringify(u, null, 1) + "\n");
  writeFileSync(join(dir, "bericht.md"), markdown(u));
  // The game ids need the gems too: our gem ids are kept unless --gemmen brings new ones.
  let lua = join(dir, "Gems.lua");
  if (withGems) await gemsLua(lua);
  if (existsSync(lua)) {
    execFileSync("node", [join(HERE, "..", "buildplaner", "make-ids.cjs"), treeF, lua, join(DATA, "builds.json"), baumF, join(dir, "build-ids.json"), `${v.version} (GGG-Export)`], { stdio: "inherit" });
    execFileSync("node", [join(HERE, "..", "gemmen", "make-gemmen.cjs"), lua, join(DATA, "builds.json"), join(dir, "gemmen-stufen.json"), `${v.version} (Path of Building, Gems.lua)`], { stdio: "inherit" });
  } else {
    // Passives and Ascendancies from the new tree, the gem ids as we have them.
    const ids = read(join(DATA, "build-ids.json"));
    const baum = read(baumF);
    const passive = {};
    for (const id of Object.keys(baum.knoten)) if (tree.nodes[id] && tree.nodes[id].stringId) passive[id] = tree.nodes[id].stringId;
    const asc = {};
    for (const c of tree.classes) for (const a of c.ascendancies) asc[a.name] = a.internalId;
    const sorted = Object.fromEntries(Object.entries(asc).sort(([a], [b]) => (a < b ? -1 : 1)));
    writeFileSync(join(dir, "build-ids.json"), JSON.stringify({ ...ids, stand: `${v.version} (GGG-Export)`, aszendenz: sorted, passive }) + "\n");
  }
  return u;
}

function same(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** The probe: 0.5.5 through the chain gives our files again; the remap finds moved points and lists missing ones. */
async function probe() {
  const vs = await versions();
  const v = vs.find((x) => x.version === "0.5.5");
  if (!v) throw new Error("0.5.5 not in GGG's export");
  const dir = opt("--aus") || join(HERE, "ausgabe-probelauf");
  const u = await run(v, dir, false);
  const ours = read(join(DATA, "passivbaum.json")), got = read(join(dir, "passivbaum.json"));
  const fails = [];
  const ka = Object.keys(ours.knoten), kb = Object.keys(got.knoten);
  if (!same(ka.sort(), kb.sort())) fails.push(`nodes ${ka.length} vs ${kb.length}`);
  let maxOff = 0;
  for (const k of ka) {
    const x = ours.knoten[k], y = got.knoten[k];
    if (!y) continue;
    maxOff = Math.max(maxOff, Math.abs(x[0] - y[0]), Math.abs(x[1] - y[1]));
    if (x[2] !== y[2] || x[3] !== y[3] || !same([...x[4]].sort(), [...y[4]].sort())) fails.push(`node ${k}`);
  }
  // Path of Building computes the places from the orbits, GGG gives them: a few px apart.
  if (maxOff > 10) fails.push(`places up to ${maxOff} px apart`);
  if (!same(ours.optionen, got.optionen)) fails.push("class options");
  if (!same(ours.starts, got.starts)) fails.push("class starts");
  if (!same(ours.namen, got.namen)) fails.push("names");
  const ascMissing = Object.keys(ours.aszendenz).filter((k) => !got.aszendenz[k]).map((k) => ours.aszendenz[k].join(": "));
  const ids = read(join(DATA, "build-ids.json")), gotIds = read(join(dir, "build-ids.json"));
  if (!same(ids.passive, gotIds.passive)) fails.push("game ids of the passives");
  if (!same(ids.aszendenz, gotIds.aszendenz)) fails.push("game ids of the Ascendancies");
  const moved = Object.keys(u.ids).length, gone = Object.values(u.bericht).reduce((a, r) => a + r.fehlt.length + r.aszendenzFehlt.length, 0);
  if (moved || gone) fails.push(`same version, yet ${moved} moved / ${gone} missing`);
  // "umgezogen" and "fehlt": a made-up next tree – Raw Power under a new id, Elemental Force gone.
  const next = JSON.parse(JSON.stringify(got));
  next.stand = "probe";
  next.knoten["999001"] = next.knoten["51184"];
  next.optionen["999001"] = next.optionen["51184"];
  delete next.knoten["51184"];
  delete next.optionen["51184"];
  for (const [id, k] of Object.entries(next.knoten)) if (k[3] === "Elemental Force") delete next.knoten[id];
  const t = plan(got, next, read(join(DATA, "builds.json")));
  if (t.ids["51184"] !== "999001") fails.push("a moved point is not found by its name");
  const anyMissing = Object.values(t.bericht).some((r) => r.fehlt.some((x) => x.name === "Elemental Force"));
  if (!anyMissing) fails.push("a point that is gone is not listed");
  // 2.1.41: an old id now used by ANOTHER point is "fehlt", never taken over (umzug.test.cjs, no network).
  try { execFileSync("node", [join(HERE, "umzug.test.cjs")], { stdio: "inherit" }); } catch { fails.push("umzug.test.cjs"); }
  console.log(`Probelauf 0.5.5: ${kb.length} Knoten, Orte bis ${maxOff} px verschieden, ${Object.keys(got.aszendenz).length} Aszendenz-Punkte` + (ascMissing.length ? ` (bei GGG nicht: ${ascMissing.join(", ")})` : ""));
  console.log(fails.length ? `FEHLER: ${fails.join("; ")}` : "OK – die Kette gibt unsere Dateien wieder, Umzug und Fehlliste arbeiten.");
  process.exit(fails.length ? 1 : 0);
}

async function main() {
  if (flag("--probelauf")) return probe();
  const vs = await versions();
  const ours = read(join(DATA, "passivbaum.json")).stand;
  const want = opt("--version");
  const v = want ? vs.find((x) => x.version === want) : vs[0];
  if (!v) throw new Error(`version ${want} not in GGG's export (there: ${vs.map((x) => x.version).join(", ")})`);
  if (!want && !newer(v.version, ours)) {
    console.log(`Noch keine neuen Baum-Daten bei GGG: neueste ${v.version} (${v.date}), unsere ${ours}.`);
    return;
  }
  const dir = opt("--aus") || join(HERE, `ausgabe-${v.version}`);
  const u = await run(v, dir, flag("--gemmen"));
  const all = Object.values(u.bericht);
  console.log(`Version ${v.version} → ${dir}: ${Object.keys(u.ids).length} Punkte umgezogen, ${all.reduce((a, r) => a + r.fehlt.length, 0)} fehlen, Aszendenz fehlt ${all.reduce((a, r) => a + r.aszendenzFehlt.length, 0)} – siehe bericht.md`);
  if (flag("--schreiben")) {
    for (const f of ["passivbaum.json", "baum-umzug.json", "build-ids.json"].concat(flag("--gemmen") ? ["gemmen-stufen.json"] : [])) copyFileSync(join(dir, f), join(DATA, f));
    console.log("In src/data/poe2/ geschrieben. Jetzt: cargo test (siehe LIESMICH.md).");
  }
}

main().catch((e) => {
  console.error("Abbruch:", e.message);
  process.exit(2);
});
