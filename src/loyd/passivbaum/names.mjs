// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
// Official DE/FR names of passive nodes: poe2db.tw/<lang>/<English_Name> → its <title>.
import { readFileSync, writeFileSync, existsSync } from "node:fs";
const [list, out] = process.argv.slice(2);
const names = JSON.parse(readFileSync(list, "utf8"));
const got = existsSync(out) ? JSON.parse(readFileSync(out, "utf8")) : {};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const slug = (n) => encodeURIComponent(n.replace(/ /g, "_")).replace(/%2C/g, ",");
for (const n of names) {
  if (got[n] && got[n].de && got[n].fr) continue;
  const e = { ...(got[n] || {}) };
  for (const l of ["de", "fr", "us"]) {
    if (e[l]) continue;
    try {
      const r = await fetch(`https://poe2db.tw/${l}/${slug(n)}`, { headers: { "User-Agent": "Mozilla/5.0" } });
      const h = await r.text();
      const title = (/<title>([^<]*?) - PoE2DB/.exec(h) || [])[1];
      e[l] = r.ok && title ? title.replace(/&#0?39;|&apos;/g, "'").replace(/&amp;/g, "&").trim() : null;
      e[l + "Passive"] = /PassiveSkills|passive-icon/.test(h);
    } catch (x) { e[l] = null; }
    await sleep(350);
  }
  got[n] = e;
  writeFileSync(out, JSON.stringify(got, null, 1));
}
console.log("done", Object.keys(got).length);
