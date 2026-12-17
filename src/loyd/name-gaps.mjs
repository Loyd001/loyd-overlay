// loyd.gg Overlay — fill the gaps in A2Tools' translated skill and buff names.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// `node src/loyd/name-gaps.mjs` (again after every upstream data merge; the Rust test
// `loyd::name_gaps::tests::the_gaps_file_is_up_to_date` fails when it is stale):
//   src/data/i18n/loyd-gaps.json ← src/data/i18n/{skills,abnormals}/*.json
//
// Some ids still carry the English name in another language although the game has a translation for that very name
// (2.1.54: 11440037/11440038 "Upward Strike" in German, every other "Upward Strike" is „Aufwärtsschlag“). The meter
// then shows the English name as a row of its own. Rule: an id whose name is the English one, when every other id with
// the same English name has one and the same translation → that translation. Several translations → left as it is.
// The A2Tools files stay as they are; the app lays this file over them (i18n.js, i18n/lookup.rs).

import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "data", "i18n");
const read = (kind, lang) => JSON.parse(readFileSync(join(root, kind, `${lang}.json`), "utf8"));

export const gapsOf = (en, other) => {
  const byEnglish = new Map();
  for (const [id, name] of Object.entries(en)) {
    const there = other[id];
    if (typeof there === "string" && there && there !== name) {
      if (!byEnglish.has(name)) byEnglish.set(name, new Set());
      byEnglish.get(name).add(there);
    }
  }
  const out = {};
  for (const id of Object.keys(en).sort((a, b) => Number(a) - Number(b))) {
    const name = en[id];
    const one = byEnglish.get(name);
    if (other[id] === name && one && one.size === 1) out[id] = [...one][0];
  }
  return out;
};

const result = {};
for (const kind of ["skills", "abnormals"]) {
  const en = read(kind, "en");
  result[kind] = {};
  for (const file of readdirSync(join(root, kind)).sort()) {
    const lang = file.replace(/\.json$/, "");
    if (lang === "en" || !file.endsWith(".json")) continue;
    const gaps = gapsOf(en, read(kind, lang));
    if (Object.keys(gaps).length) result[kind][lang] = gaps;
  }
}
writeFileSync(join(root, "loyd-gaps.json"), JSON.stringify(result, null, 1) + "\n");
for (const kind of Object.keys(result)) {
  console.log(kind, Object.entries(result[kind]).map(([l, g]) => `${l} ${Object.keys(g).length}`).join(", "));
}
