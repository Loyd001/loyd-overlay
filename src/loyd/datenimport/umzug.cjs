// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.41: the passive tree changed (1.0) – what becomes of each build's points.
// Old and new tree (our passivbaum.json, made by make-baum.cjs) and builds.json (loyd.gg):
//  - "bleibt": the point is there with the same name (the app draws the new way itself),
//  - "umbenannt": the same id, another name – listed (its effect may have changed),
//  - "umgezogen": the id is gone, a point of the same name is there – the nearest one to the old
//    place; written to baum-umzug.json (`ids`: old → new), the app reads it (builds.rs),
//  - "fehlt": no point of that name – listed, never guessed.
// Ascendancy points: there by Ascendancy and name, or "fehlt".
//
//   node umzug.cjs <passivbaum alt> <passivbaum neu> <builds.json> <baum-umzug.json> [bericht.md]
const fs = require("fs");

const CLASS = { warrior: "Warrior", ranger: "Ranger", huntress: "Huntress", mercenary: "Mercenary", monk: "Monk", witch: "Witch", sorceress: "Sorceress", druid: "Druid", duelist: "Duelist", shadow: "Shadow" };

function nameOf(baum, id, cls) {
  const o = (baum.optionen || {})[id];
  if (o && o[cls]) return o[cls];
  const k = (baum.knoten || {})[id];
  return k ? k[3] : null;
}

function plan(alt, neu, builds) {
  const ids = {}, bericht = {};
  // Every name of the new tree → its ids (also the class options).
  const byName = {};
  for (const [id, k] of Object.entries(neu.knoten || {})) (byName[k[3]] ||= []).push(id);
  for (const [id, o] of Object.entries(neu.optionen || {})) for (const n of Object.values(o)) if (n) (byName[n] ||= []).push(id);
  const ascNew = new Set(Object.values(neu.aszendenz || {}).map(([a, n]) => `${a}|${n}`));
  for (const b of builds.builds || []) {
    const cls = CLASS[b.cls] || "";
    const r = { klasse: cls, bleibt: 0, umbenannt: [], umgezogen: [], fehlt: [], aszendenzFehlt: [] };
    for (const s of b.passivWeg || []) {
      for (const n of s.knoten || []) {
        const id = String(n.id);
        const old = nameOf(alt, id, cls) || n.en || n.de || "?";
        const now = nameOf(neu, id, cls);
        if (now === old) {
          r.bleibt++;
        } else if (now) {
          r.umbenannt.push({ punkt: n.punkt, id, alt: old, neu: now });
        } else {
          const at = (alt.knoten || {})[id];
          const cands = [...new Set(byName[old] || [])].filter((c) => nameOf(neu, c, cls) === old);
          if (!cands.length) {
            r.fehlt.push({ punkt: n.punkt, id, name: old });
            continue;
          }
          const d = (c) => (at ? Math.hypot(neu.knoten[c][0] - at[0], neu.knoten[c][1] - at[1]) : 0);
          const best = cands.sort((a, b2) => d(a) - d(b2))[0];
          ids[id] = best;
          r.umgezogen.push({ punkt: n.punkt, alt: id, neu: best, name: old, abstand: Math.round(d(best)), kandidaten: cands.length });
        }
      }
    }
    const asc = b.asc && (b.asc.en || b.asc);
    // One point per trial ({ pruefung, knoten: { id, en … } }): there by id, else by Ascendancy and name.
    for (const s of b.aszendenzWeg || []) {
      for (const n of [].concat(s.knoten || [])) {
        const nm = n && (n.en || n.name);
        const byId = n && n.id != null && (neu.aszendenz || {})[String(n.id)];
        if (nm && !(byId && byId[1] === nm) && !(asc && ascNew.has(`${asc}|${nm}`))) r.aszendenzFehlt.push(nm);
      }
    }
    bericht[b.slug] = r;
  }
  return { format: "loyd-poe2-baum-umzug", version: 1, von: alt.stand, nach: neu.stand, ids, bericht };
}

function markdown(u) {
  const lines = [`# Passivbaum ${u.von} → ${u.nach}: Build-Wege`, ""];
  for (const [slug, r] of Object.entries(u.bericht)) {
    const bad = r.fehlt.length + r.aszendenzFehlt.length;
    lines.push(`## ${slug} (${r.klasse}) – ${bad ? "⚠️ PRÜFEN" : "ok"}`);
    lines.push(`- bleibt: ${r.bleibt}, umgezogen: ${r.umgezogen.length}, umbenannt: ${r.umbenannt.length}, fehlt: ${r.fehlt.length}, Aszendenz fehlt: ${r.aszendenzFehlt.length}`);
    for (const x of r.fehlt) lines.push(`  - FEHLT Punkt ${x.punkt}: ${x.name} (alt ${x.id})`);
    for (const x of r.umgezogen) lines.push(`  - umgezogen Punkt ${x.punkt}: ${x.name} ${x.alt} → ${x.neu} (${x.abstand} px${x.kandidaten > 1 ? `, ${x.kandidaten} Kandidaten` : ""})`);
    for (const x of r.umbenannt) lines.push(`  - umbenannt Punkt ${x.punkt} (${x.id}): ${x.alt} → ${x.neu}`);
    for (const x of r.aszendenzFehlt) lines.push(`  - FEHLT Aszendenz: ${x}`);
    lines.push("");
  }
  return lines.join("\n");
}

module.exports = { plan, markdown };

if (require.main === module) {
  const [altF, neuF, buildsF, outF, mdF] = process.argv.slice(2);
  const u = plan(JSON.parse(fs.readFileSync(altF, "utf8")), JSON.parse(fs.readFileSync(neuF, "utf8")), JSON.parse(fs.readFileSync(buildsF, "utf8")));
  fs.writeFileSync(outF, JSON.stringify(u, null, 1) + "\n");
  if (mdF) fs.writeFileSync(mdF, markdown(u));
  const all = Object.values(u.bericht);
  console.log("builds", all.length, "moved ids", Object.keys(u.ids).length, "missing points", all.reduce((a, r) => a + r.fehlt.length, 0), "missing asc", all.reduce((a, r) => a + r.aszendenzFehlt.length, 0));
}
