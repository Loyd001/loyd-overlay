// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.41: the passive tree changed (1.0) – what becomes of each build's point, checked by id AND name
// (GGG's 1.0 export gave some old ids to OTHER points – an id alone is no proof). The name is the
// build's (builds.json `en`); a point counts as the same when that name is the node's name or one of
// its class names (the tree's options: "Raw Power" is "Raw Destruction" for a witch).
//  - "bleibt": same id, same name,
//  - "umgezogen": a point of that name under another id – the nearest one to the old place; written
//    to baum-umzug.json (`ids`: old → new), the app reads it (builds.rs),
//  - "fehlt": no point of that name – listed with what the old id is now ("jetzt"), never taken over
//    and never guessed. The app does the same check (baum.rs `known_as`).
// Weapon set points (`passivSet`) the same way, listed apart ("waffenset").
// Ascendancy points: there by id and name, or by Ascendancy and name, else "fehlt".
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

/** Every name a node goes by: its own and its class names. */
function namesOf(baum, id) {
  const k = (baum.knoten || {})[id];
  if (!k) return new Set();
  return new Set([k[3], ...Object.values((baum.optionen || {})[id] || {})].filter(Boolean));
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
    const r = { klasse: cls, bleibt: 0, umgezogen: [], fehlt: [], waffenset: [], aszendenzFehlt: [] };
    const sets = [["weg", b.passivWeg || []], ["set", [].concat(b.passivSet || [])]];
    for (const [kind, list] of sets) {
      for (const s of list) {
        for (const n of s.knoten || []) {
          const id = String(n.id);
          const name = n.en || nameOf(alt, id, cls) || "?";
          const at = (alt.knoten || {})[id] || (neu.knoten || {})[id];
          let x;
          if (namesOf(neu, id).has(name)) {
            x = { art: "bleibt" };
          } else {
            const cands = [...new Set(byName[name] || [])].filter((c) => c !== id && namesOf(neu, c).has(name));
            if (cands.length) {
              const d = (c) => (at ? Math.hypot(neu.knoten[c][0] - at[0], neu.knoten[c][1] - at[1]) : 0);
              const best = cands.sort((a, b2) => d(a) - d(b2))[0];
              x = { art: "umgezogen", punkt: n.punkt, alt: id, neu: best, name, abstand: Math.round(d(best)), kandidaten: cands.length };
              ids[id] = best;
            } else {
              x = { art: "fehlt", punkt: n.punkt, id, name, jetzt: nameOf(neu, id, cls) };
            }
          }
          if (kind === "set") {
            if (x.art !== "bleibt") r.waffenset.push(x);
          } else if (x.art === "bleibt") r.bleibt++;
          else if (x.art === "umgezogen") r.umgezogen.push(x);
          else r.fehlt.push(x);
        }
      }
    }
    const asc = b.asc && (b.asc.en || b.asc);
    // One point per trial ({ pruefung, knoten: { id, en … } }): there by id and name, else by Ascendancy and name.
    for (const s of b.aszendenzWeg || []) {
      for (const n of [].concat(s.knoten || [])) {
        const nm = n && (n.en || n.name);
        const byId = n && n.id != null && (neu.aszendenz || {})[String(n.id)];
        if (nm && !(byId && byId[1] === nm) && !(asc && ascNew.has(`${asc}|${nm}`))) r.aszendenzFehlt.push(nm);
      }
    }
    bericht[b.slug] = r;
  }
  return { format: "loyd-poe2-baum-umzug", version: 2, von: alt.stand, nach: neu.stand, ids, bericht };
}

function markdown(u) {
  const lines = [`# Passivbaum ${u.von} → ${u.nach}: Build-Wege`, ""];
  for (const [slug, r] of Object.entries(u.bericht)) {
    const bad = r.fehlt.length + r.aszendenzFehlt.length + (r.waffenset || []).filter((x) => x.art === "fehlt").length;
    lines.push(`## ${slug} (${r.klasse}) – ${bad ? "⚠️ PRÜFEN" : "ok"}`);
    lines.push(`- bleibt: ${r.bleibt}, umgezogen: ${r.umgezogen.length}, fehlt: ${r.fehlt.length}, Waffenset: ${(r.waffenset || []).length}, Aszendenz fehlt: ${r.aszendenzFehlt.length}`);
    for (const x of r.fehlt) lines.push(`  - FEHLT Punkt ${x.punkt}: ${x.name} (alt ${x.id}${x.jetzt ? `, dort jetzt „${x.jetzt}“` : ""})`);
    for (const x of r.waffenset || []) lines.push(x.art === "fehlt" ? `  - FEHLT Waffenset: ${x.name} (alt ${x.id}${x.jetzt ? `, dort jetzt „${x.jetzt}“` : ""})` : `  - umgezogen Waffenset: ${x.name} ${x.alt} → ${x.neu}`);
    for (const x of r.umgezogen) lines.push(`  - umgezogen Punkt ${x.punkt}: ${x.name} ${x.alt} → ${x.neu} (${x.abstand} px${x.kandidaten > 1 ? `, ${x.kandidaten} Kandidaten` : ""})`);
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
