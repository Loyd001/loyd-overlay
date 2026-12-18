#!/usr/bin/env node
// 2.2.0: checks every .build file of the app against the game's own data – no gem twice at any
// level, every id from GGG's passive tree export and the game's gem list.
//
//   node src/loyd/buildplaner/pruefe-builddateien.mjs <ordner> <data.json> <Gems.lua>
//
// <ordner>: the files, written by the Rust test (LOYD_BUILD_OUT=<ordner> cargo test --lib
//   --no-default-features --features desktop,loyd-net write_all_build_files -- --ignored),
//   as <ordner>/<de|en|fr>/<slug>.build.
// <data.json>: GGG's export, github.com/grindinggear/poe2-skilltree-export (branch main).
// <Gems.lua>: Path of Building PoE2 (dev), src/Data/Gems.lua – the game's gem ids.
// Ends with exit code 1 on any problem.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const [dir, dataPath, gemsPath] = process.argv.slice(2);
if (!gemsPath) {
  console.error("node pruefe-builddateien.mjs <ordner> <data.json> <Gems.lua>");
  process.exit(2);
}
const data = JSON.parse(readFileSync(dataPath, "utf8"));
const passives = new Set(Object.values(data.nodes).map((n) => n.id).filter(Boolean));
const ascs = new Set(data.classes.flatMap((c) => (c.ascendancies || []).map((a) => a.id)));
// The game's own id of a gem is its `gameId` (the table key is Path of Building's).
const gems = new Set([...readFileSync(gemsPath, "utf8").matchAll(/gameId = "(Metadata\/Items\/Gems?\/[^"]+)"/g)].map((m) => m[1]));

const fehler = [];
const on = (iv, l) => Array.isArray(iv) ? iv[0] <= l && l <= iv[1] : iv <= l;
let files = 0, ids = 0;
for (const lang of readdirSync(dir).filter((x) => /^(de|en|fr)$/.test(x))) {
  for (const f of readdirSync(join(dir, lang)).filter((x) => x.endsWith(".build"))) {
    files++;
    const b = JSON.parse(readFileSync(join(dir, lang, f), "utf8"));
    const where = `${lang}/${f}`;
    const pids = (b.passives || []).map((p) => (typeof p === "string" ? p : p.id));
    if (new Set(pids).size !== pids.length) fehler.push(`${where}: Passivpunkt doppelt`);
    for (const p of pids) { ids++; if (!passives.has(p)) fehler.push(`${where}: Passivpunkt ${p} nicht im GGG-Export`); }
    if (b.ascendancy) { ids++; if (!ascs.has(b.ascendancy)) fehler.push(`${where}: Aszendenz ${b.ascendancy} nicht im GGG-Export`); }
    const skills = b.skills || [];
    for (const s of skills) {
      ids++; if (!gems.has(s.id)) fehler.push(`${where}: Fertigkeit ${s.id} nicht in den Spieldaten`);
      for (const u of s.support_skills || []) { ids++; if (!gems.has(u.id)) fehler.push(`${where}: Unterstützung ${u.id} nicht in den Spieldaten`); }
    }
    const told = new Set(); // each doubled gem once per file (from its first level)
    for (let l = 1; l <= 100; l++) {
      const s = skills.filter((x) => on(x.level_interval, l));
      const sk = s.map((x) => x.id), su = s.flatMap((x) => (x.support_skills || []).filter((u) => on(u.level_interval, l)).map((u) => u.id));
      for (const [what, list] of [["Fertigkeit", sk], ["Unterstützung", su]]) {
        for (const d of new Set(list.filter((x, i) => list.indexOf(x) !== i))) {
          if (!told.has(d)) { told.add(d); fehler.push(`${where}: ${what} doppelt ab Stufe ${l}: ${d}`); }
        }
      }
    }
  }
}
console.log(`${files} Dateien, ${ids} IDs geprüft gegen GGG-Export (${passives.size} Punkte, ${ascs.size} Aszendenzen) und ${gems.size} Gemmen.`);
if (fehler.length) {
  console.log([...new Set(fehler)].slice(0, 60).join("\n"));
  console.log(`✗ ${fehler.length} Probleme`);
  process.exit(1);
}
console.log("✓ Keine Gemme doppelt, alle IDs passen.");
