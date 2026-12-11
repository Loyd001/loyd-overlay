// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.41: the German and French passive names we already have (passivbaum.json `namen`) as the
// input make-baum.cjs reads (namen-i18n.json) – a new tree keeps every name that is still there;
// the names it lacks are listed (fetch them with ../passivbaum/names.mjs, then run again).
//
//   node namen-aus-baum.cjs <passivbaum.json (old)> <tree.json (new)> <namen-i18n.json> [fehlen.json]
const fs = require("fs");

function i18nFrom(baum) {
  const out = {};
  for (const [en, [de, fr]] of Object.entries(baum.namen || {})) out[en] = { de, fr, dePassive: true, frPassive: true, us: en };
  return out;
}

/** The English names of the new tree's passives (main tree and class options) we have no German/French for. */
function missing(i18n, tree) {
  const want = new Set();
  for (const n of Object.values(tree.nodes || {})) {
    if (n.ascendancyName || !n.name) continue;
    want.add(n.name);
    for (const o of Object.values(n.options || {})) if (o.name) want.add(o.name);
  }
  return [...want].filter((n) => !i18n[n]).sort();
}

module.exports = { i18nFrom, missing };

if (require.main === module) {
  const [baumFile, treeFile, outFile, missFile] = process.argv.slice(2);
  const i18n = i18nFrom(JSON.parse(fs.readFileSync(baumFile, "utf8")));
  fs.writeFileSync(outFile, JSON.stringify(i18n, null, 1));
  if (treeFile && missFile) {
    const m = missing(i18n, JSON.parse(fs.readFileSync(treeFile, "utf8")));
    fs.writeFileSync(missFile, JSON.stringify(m, null, 1));
    console.log("names kept", Object.keys(i18n).length, "missing", m.length);
  }
}
