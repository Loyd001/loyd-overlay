// loyd-overlay: the passive tree of a new game version from loyd.gg's own data (read only), since 1.0.1.
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.
//
//   node src/loyd/passivbaum/aus-loyd-gg.mjs <Ordner mit loyd.ggs Dateien> [--pruefen]
//
// <Ordner>: a copy of loyd.gg's data/poe2/baum.json, baum-text.<de|en|fr>.json, scripts/quellen/poe2-build-ids.json and
// poe2-aszendenz-baum.json (`git archive <zweig> … | tar -x`; that project is never changed from here).
// Writes in src/data/poe2/: passivbaum.json, build-ids.json (only `passive`), aszendenz-baum.json, aszendenz-namen.json.
// --pruefen: writes nothing; only says whether loyd.gg's tree gives our file again (its points, links, class names).
//
// What it keeps from ours: the names we have (a name the game has twice stays as it is), `warum`, `wahl` with effects.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [, , dir, flag] = process.argv;
if (!dir) {
  console.error("node src/loyd/passivbaum/aus-loyd-gg.mjs <Ordner> [--pruefen]");
  process.exit(2);
}
const J = (f) => JSON.parse(readFileSync(f, "utf8"));
const OUT = "src/data/poe2/";
const B = J(join(dir, "data/poe2/baum.json"));
const T = Object.fromEntries(["de", "en", "fr"].map((l) => [l, J(join(dir, `data/poe2/baum-text.${l}.json`))]));
const IDS = J(join(dir, "scripts/quellen/poe2-build-ids.json")), ASC = J(join(dir, "scripts/quellen/poe2-aszendenz-baum.json"));
const old = J(OUT + "passivbaum.json"), oldIds = J(OUT + "build-ids.json"), oldAsc = J(OUT + "aszendenz-baum.json"), oldAscNames = J(OUT + "aszendenz-namen.json");
const en = (id) => (T.en.text[id] || [])[0];
// loyd.gg's kinds → ours (0 small, 1 notable, 2 keystone, 3 attribute, 4 jewel socket, 5 class start).
const ART = { 0: 0, 1: 1, 2: 2, 3: 4, 5: 5, 6: 3 };

const knoten = {}, aszendenz = {}, optionen = {}, varianten = {};
for (const [id, n] of Object.entries(B.nodes)) {
  if (n[4] !== -1) {
    if (n[2] !== 4) aszendenz[id] = [B.asc[n[4]].name, en(id)];
    continue;
  }
  knoten[id] = [n[0], n[1], ART[n[2]], en(id), []];
  if (n[2] === 6) optionen[id] = { 0: "Strength", 1: "Dexterity", 2: "Intelligence" };
}
for (const [x, y] of B.edges) {
  const [a, b] = [Math.min(x, y), Math.max(x, y)];
  if (a !== b && knoten[a] && knoten[b] && !knoten[a][4].includes(b)) knoten[a][4].push(b);
}
for (const [cls, m] of Object.entries(B.varianten)) {
  for (const [id, [text, icon]] of Object.entries(m)) {
    (optionen[id] ||= {})[cls] = en(text);
    if (B.icons[icon]) (varianten[id] ||= {})[cls] = B.icons[icon][4].toLowerCase();
  }
}

const flat = (o) => JSON.stringify(Object.keys(o).sort((a, b) => a - b).map((k) => [k, Array.isArray(o[k]) ? o[k].map((x) => (Array.isArray(x) ? [...x].sort((a, b) => a - b) : x)) : Object.entries(o[k]).sort()]));
const same = { knoten: flat(knoten) === flat(old.knoten), optionen: flat(optionen) === flat(old.optionen), aszendenz: flat(aszendenz) === flat(old.aszendenz), varianten: flat(varianten) === flat(old.varianten) };
console.log(`loyd.gg ${B.stand}, ours ${old.stand}: the same`, JSON.stringify(same));
if (flag === "--pruefen") process.exit(Object.values(same).every(Boolean) ? 0 : 1);

// Points that kept their number and place and got another name: the names before ("frueher"), so a builds.json that still
// says the old name means the same point – in either order of the updates.
const frueher = { ...(old.frueher || {}) };
for (const [id, k] of Object.entries(knoten)) {
  const o = old.knoten[id];
  if (o && o[3] !== k[3] && Math.hypot(o[0] - k[0], o[1] - k[1]) < 60) frueher[id] = [...new Set([...(frueher[id] || []), o[3]])];
}

// Names: the game's, the one used most; ours stay when the game (still) uses them for a point of that name.
const said = {};
for (const id of Object.keys(T.en.text)) {
  const e = en(id);
  if (!e) continue;
  for (const l of ["de", "fr"]) {
    const n = ((T[l].text[id] || [])[0] || "").trim();
    if (n && !n.startsWith("~")) ((said[e] ||= { de: {}, fr: {} })[l][n] = (said[e][l][n] || 0) + 1);
  }
}
const most = (m, e) => Object.entries(m).filter(([n]) => n !== e).sort((a, b) => b[1] - a[1])[0]?.[0];
// "…" or "...", a space or a full stop at the end: no other name.
const plain = (s) => String(s || "").replace(/…/g, "...").replace(/\s+/g, " ").replace(/([^.])\.$/, "$1").trim();
const namen = { ...old.namen };
let neu = 0, anders = [];
const used = new Set([...Object.values(knoten).map((k) => k[3]), ...Object.values(optionen).flatMap((o) => Object.values(o)), ...Object.values(aszendenz).map((a) => a[1]), ...Object.values(B.aszVarianten).flatMap((v) => Object.values(v.knoten).map(([t]) => en(t)))]);
for (const e of used) {
  const s = said[e] || { de: {}, fr: {} }, was = old.namen[e];
  const pick = (l, i) => (was && was[i] !== e && (s[l][was[i]] || !most(s[l], e)) ? was[i] : most(s[l], e) || (was ? was[i] : undefined));
  const de = pick("de", 0), fr = pick("fr", 1);
  // No German name: the app shows loyd.gg's own one or the English (baum.rs `name_text`).
  if (!de) continue;
  const now = [de, fr || e].map((n, i) => (was && plain(was[i]) === plain(n) ? was[i] : n));
  if (!was) neu++;
  else if (was[0] !== now[0] || was[1] !== now[1]) anders.push(`${e}: ${was.join(" | ")} → ${now.join(" | ")}`);
  namen[e] = now;
}

const wahl = { ...old.wahl };
// A choice made of points of its own (1.0.1: two more ways of the Pathfinder's „Path Seeker“).
for (const [at, list] of Object.entries(B.wahl)) {
  for (const id of list.filter((x) => B.nodes[x])) {
    const l = (wahl[at] ||= []);
    if (!l.some((c) => c.id === id)) l.push({ id, en: en(id) });
  }
}
const quest = Object.fromEntries(Object.keys(B.quest || {}).map((id) => [id, ["de", "en", "fr"].map((l) => ((T[l].quest || {})[id] || T.en.quest[id])[0])]));
const doc = {
  format: old.format, version: old.version, stand: B.stand,
  quelle: `GGG, github.com/grindinggear/poe2-skilltree-export (Version ${B.stand}, Commit ${B.commit.slice(0, 8)}), über loyd.ggs baum.json; deutsche und französische Namen: Spieltexte (loyd.ggs baum-text), siehe src/loyd/passivbaum/aus-loyd-gg.mjs.`,
  hinweis: old.hinweis.split(" quest:")[0] + " quest: kostenlose Belohnungen aus der Kampagne, id → [deutsch, englisch, französisch]; nicht wählbar, zählen nie als gesetzter Punkt. frueher: Namen, die ein Punkt am selben Platz vorher hatte.",
  starts: old.starts, knoten, optionen, aszendenz, namen, warum: old.warum, varianten, aszendenzVarianten: old.aszendenzVarianten, wahl, quest, frueher,
};
writeFileSync(OUT + "passivbaum.json", JSON.stringify(doc));

writeFileSync(OUT + "build-ids.json", JSON.stringify({ ...oldIds, stand: IDS.stand, passive: IDS.passive }) + "\n");

// The Ascendancy circles with the places of their points (loyd.gg's file has none; new ones from its tree).
const baum = {};
for (const [a, x] of Object.entries(ASC.baum)) {
  baum[a] = { start: x.start, knoten: {} };
  for (const [id, k] of Object.entries(x.knoten)) {
    const xy = B.nodes[id] ? B.nodes[id].slice(0, 2) : oldAsc.baum[a]?.knoten[id]?.xy;
    if (!xy) throw new Error(`${a} ${id}: no place`);
    baum[a].knoten[id] = { id: k.id, name: k.name, links: k.links, xy };
  }
}
writeFileSync(OUT + "aszendenz-baum.json", JSON.stringify({ ...oldAsc, quelle: `GGG poe2-skilltree-export (${B.stand}), über loyd.ggs Daten`, stand: B.stand, baum }) + "\n");

const ascNamen = { ...oldAscNames.namen };
for (const a of Object.values(ASC.baum)) {
  for (const [id, k] of Object.entries(a.knoten)) {
    const n = {};
    for (const l of ["de", "fr"]) {
      const t = ((T[l].text[id] || [])[0] || "").trim(), t2 = t && !t.startsWith("~") && t !== k.name ? t : ascNamen[k.id]?.[l] || (t === k.name ? t : "");
      if (t2) n[l] = t2;
    }
    if (Object.keys(n).length) ascNamen[k.id] = n;
  }
}
writeFileSync(OUT + "aszendenz-namen.json", JSON.stringify({ ...oldAscNames, quelle: `loyd.gg baum-text.de/fr.json (Spieltexte, ${B.stand}) – Namen der Aszendenz-Punkte auf Deutsch und Französisch; fehlt einer, gilt der englische aus aszendenz-baum.json`, namen: ascNamen }) + "\n");
console.log(`${Object.keys(knoten).length} points, ${Object.keys(quest).length} campaign rewards, renamed ${Object.keys(frueher).length}, names: ${neu} new, ${anders.length} other\n${anders.join("\n")}`);
