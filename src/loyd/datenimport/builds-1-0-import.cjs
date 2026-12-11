// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.43: the builds the loyd.gg chat makes for the new classes (format of build-1-0.json, "vorschau"),
// read 1:1 and checked against GGG's 1.0 tree (our passivbaum.json) – nothing guessed, nothing fixed:
//  - every passive point by id AND name; the name must be the one the build's class sees (class variants),
//  - the way must be reachable from the class's start,
//  - every Ascendancy point by id AND name for the build's Ascendancy; at a point with a choice the
//    choice must be one of the game's ("wahl": { effect } or { id } or { en }),
//  - gems: removed in 1.0 = error; not known yet (no 1.0 gem data) = note "Stufe folgt",
//  - texts in de/en/fr, labels, difficulty.
// Errors: listed, exit 1, nothing written. --schreiben (no errors): into build-1-0.json "vorschau"
// (a build of the same slug replaced, the others kept).
//
//   node builds-1-0-import.cjs <builds vom loyd.gg-Chat.json> [--schreiben] [--bericht bericht.md]
const fs = require("fs");
const path = require("path");

const DATA = path.join(__dirname, "..", "..", "data", "poe2");
const CLASS = { warrior: "Warrior", ranger: "Ranger", huntress: "Huntress", mercenary: "Mercenary", monk: "Monk", witch: "Witch", sorceress: "Sorceress", druid: "Druid", duelist: "Duelist", shadow: "Shadow" };
const MARKS = ["vorschau", "community-favorit", "endgame-ziel"];
const DIFF = ["leicht", "mittel", "schwer"];
const KINDS = ["gemme", "unterstuetzung", "geist"];
const read = (f) => JSON.parse(fs.readFileSync(f, "utf8"));

/** The builds in a file of the chat: an array, { builds: […] } or { vorschau: […] }. */
function buildsOf(doc) {
  if (Array.isArray(doc)) return doc;
  return doc.vorschau || doc.builds || [];
}

function texts(t) {
  return !!t && ["de", "en", "fr"].every((l) => typeof t[l] === "string" && t[l].trim());
}

/** Checks one build; returns { fehler: [...], hinweise: [...], punkte }. */
function check(b, baum, gems) {
  const fehler = [], hinweise = [];
  const err = (s) => fehler.push(s), note = (s) => hinweise.push(s);
  if (!/^[a-z0-9-]+$/.test(b.slug || "")) err(`slug fehlt oder ungültig: ${JSON.stringify(b.slug)}`);
  const cls = CLASS[b.cls];
  if (!cls) err(`cls unbekannt: ${JSON.stringify(b.cls)}`);
  if (!texts(b.title)) err("title braucht de/en/fr");
  const asc = b.asc && b.asc.en;
  const ascs = new Set(Object.values(baum.aszendenz).map(([a]) => a).concat(Object.keys(baum.aszendenzVarianten || {})));
  if (!asc || !ascs.has(asc)) err(`Aszendenz unbekannt: ${JSON.stringify(asc)}`);
  if (b.diff != null && !DIFF.includes(b.diff)) err(`diff muss leicht/mittel/schwer sein: ${b.diff}`);
  for (const m of b.kennzeichen || []) if (!MARKS.includes(m)) err(`kennzeichen unbekannt: ${m} (erlaubt: ${MARKS.join(", ")})`);
  for (const k of ["staerken", "schwaechen"]) for (const t of b[k] || []) if (!texts(t)) err(`${k}: jeder Eintrag braucht de/en/fr`);
  if (b.fuerWen != null && !texts(b.fuerWen)) err("fuerWen braucht de/en/fr");

  // Passive points: id AND the name the class sees.
  const nameFor = (id) => {
    const o = (baum.optionen || {})[id];
    return (o && o[cls]) || (baum.knoten[id] || [])[3];
  };
  const ids = [];
  let last = 0;
  for (const s of b.passivWeg || []) {
    if (!texts(s.warum)) note(`Abschnitt ${s.von}–${s.bis}: warum ohne de/en/fr`);
    for (const n of s.knoten || []) {
      const id = String(n.id);
      if (!baum.knoten[id]) { err(`Punkt ${n.punkt}: Nummer ${id} gibt es im 1.0-Baum nicht (${n.en})`); continue; }
      const want = nameFor(id);
      if (n.en !== want) {
        const base = baum.knoten[id][3];
        err(n.en === base ? `Punkt ${n.punkt}: ${id} heißt für ${cls} „${want}“ (Klassen-Variante), nicht „${base}“`
          : `Punkt ${n.punkt}: Nummer ${id} ist „${want}“, nicht „${n.en}“ – nie übernommen`);
      }
      if (!Number.isInteger(n.punkt) || n.punkt <= last) err(`Punkt ${n.punkt} (${n.en}): Punkt-Nummern müssen aufsteigen`);
      last = Number.isInteger(n.punkt) ? n.punkt : last;
      ids.push(id);
    }
  }
  if (!ids.length) err("passivWeg ohne Punkte");
  // Reachable from the class's start (never through another start).
  const start = cls && baum.starts[cls] != null ? String(baum.starts[cls]) : null;
  if (start) {
    const adj = {};
    for (const [id, k] of Object.entries(baum.knoten)) for (const to of k[4] || []) { (adj[id] ||= []).push(String(to)); (adj[to] ||= []).push(id); }
    const starts = new Set(Object.values(baum.starts).map(String));
    const seen = new Set([start]);
    const q = [start];
    while (q.length) { const x = q.shift(); for (const y of adj[x] || []) if (!seen.has(y) && (!starts.has(y) || y === start)) { seen.add(y); q.push(y); } }
    for (const id of ids) if (baum.knoten[id] && !seen.has(id)) err(`${id} (${nameFor(id)}) ist vom Start der Klasse ${cls} nicht erreichbar`);
  }

  // Ascendancy: id AND name for the build's Ascendancy, the choice where the game asks for one.
  const variant = (baum.aszendenzVarianten || {})[asc];
  const ascName = (id) => {
    const a = baum.aszendenz[id];
    if (!a) return null;
    if (variant) return a[0] === variant.basis ? variant.namen[id] || a[1] : null;
    return a[0] === asc ? a[1] : null;
  };
  const trials = new Set();
  for (const s of b.aszendenzWeg || []) {
    if (![1, 2, 3, 4].includes(s.pruefung)) err(`aszendenzWeg: pruefung muss 1–4 sein (${s.pruefung})`);
    trials.add(s.pruefung);
    for (const n of [].concat(s.knoten || [])) {
      const id = String(n.id);
      const real = ascName(id);
      if (!real) { err(`Aszendenz ${id} (${n.en}) gehört nicht zu ${asc}`); continue; }
      if (real !== n.en) err(`Aszendenz ${id} ist „${real}“, nicht „${n.en}“ – nie übernommen`);
      const choices = (baum.wahl || {})[id];
      const w = s.wahl || n.wahl;
      if (choices && !w) err(`Aszendenz ${real}: Wahl fehlt (eine von: ${choices.map((c) => c.en).join(" | ")})`);
      if (w && !choices) err(`Aszendenz ${real}: hat keine Wahl, aber „wahl“ ist angegeben`);
      if (w && choices) {
        const hit = choices.filter((c) => (w.effect != null && c.effect === w.effect) || (w.id != null && c.id === w.id) || (w.effect == null && w.id == null && c.en === w.en));
        if (hit.length !== 1) err(`Aszendenz ${real}: Wahl ${JSON.stringify(w)} ${hit.length ? "nicht eindeutig – effect angeben" : "gibt es nicht"} (${choices.map((c) => `${c.en} = ${c.effect ?? "id " + c.id}`).join(" | ")})`);
        else if (w.en && hit[0].en !== w.en) err(`Aszendenz ${real}: Wahl ${w.effect ?? w.id} heißt „${hit[0].en}“, nicht „${w.en}“`);
      }
    }
  }
  if (b.aszendenzWeg && !trials.size) err("aszendenzWeg leer");

  // Gems: removed = error, unknown yet = note.
  const gemNames = [];
  for (const s of b.gemmen || []) {
    if (s.akt != null && !(Number.isInteger(s.akt) && s.akt >= 1 && s.akt <= 6)) err(`gemmen: akt muss 1–6 sein (${s.akt})`);
    if (!Number.isInteger(s.ab)) err(`gemmen: ab (Stufe) fehlt in ${JSON.stringify(s.abschnitt)}`);
    for (const x of s.neu || []) {
      if (!KINDS.includes(x.art)) err(`gemmen: art muss ${KINDS.join("/")} sein (${x.art})`);
      if (x.gemme) gemNames.push(x.gemme.en);
      if (x.unterstuetzung) gemNames.push(x.unterstuetzung.en);
    }
    for (const g of s.gruppen || []) {
      if (g.gemme) gemNames.push(g.gemme.en);
      for (const u of g.unterstuetzungen || []) gemNames.push(u.en);
    }
  }
  for (const en of new Set(gemNames.filter(Boolean))) {
    const low = en.toLowerCase();
    if (gems.removed.has(low)) err(`Gemme „${en}“ ist in 1.0 entfernt`);
    else if (!gems.known.has(low)) note(`Gemme „${en}“: in den Spieldaten noch unbekannt – „Stufe folgt“`);
  }
  return { fehler, hinweise, punkte: ids.length };
}

function gemTable() {
  const ids = read(path.join(DATA, "build-ids.json"));
  const g10 = read(path.join(DATA, "gemmen-1-0.json"));
  const names = read(path.join(DATA, "gemmen-namen.json"));
  const known = new Set([...Object.keys(ids.gemmen || {}), ...Object.keys(ids.unterstuetzungen || {}), ...Object.keys(names.namen || {}),
    ...Object.values(g10.umbenannt || {}), ...((g10.neu || {}).fertigkeiten || []), ...((g10.neu || {}).unterstuetzungen || [])].map((s) => String(s).toLowerCase()));
  const removed = new Set((g10.entfernt || []).map((s) => s.toLowerCase()));
  return { known, removed };
}

function run(file, opts = {}) {
  const baum = opts.baum || read(path.join(DATA, "passivbaum.json"));
  const gems = opts.gems || gemTable();
  const list = buildsOf(typeof file === "string" ? read(file) : file);
  const result = {};
  const slugs = new Set();
  for (const b of list) {
    const r = check(b, baum, gems);
    if (slugs.has(b.slug)) r.fehler.push(`slug doppelt: ${b.slug}`);
    slugs.add(b.slug);
    result[b.slug || "?"] = r;
  }
  return { list, result, ok: list.length > 0 && Object.values(result).every((r) => !r.fehler.length) };
}

function markdown(out, stand) {
  const lines = [`# Builds vom loyd.gg-Chat gegen den Passivbaum ${stand}`, ""];
  for (const [slug, r] of Object.entries(out.result)) {
    lines.push(`## ${slug} – ${r.fehler.length ? `❌ ${r.fehler.length} Fehler` : "✅ ok"} (${r.punkte} Punkte)`);
    for (const f of r.fehler) lines.push(`- FEHLER: ${f}`);
    for (const h of r.hinweise) lines.push(`- Hinweis: ${h}`);
    lines.push("");
  }
  return lines.join("\n");
}

/** Into build-1-0.json "vorschau": same slug replaced, the others kept. */
function write(list) {
  const f = path.join(DATA, "build-1-0.json");
  const doc = read(f);
  const vs = doc.vorschau || [];
  for (const b of list) {
    const i = vs.findIndex((x) => x.slug === b.slug);
    if (i >= 0) vs[i] = b; else vs.push(b);
  }
  doc.vorschau = vs;
  fs.writeFileSync(f, JSON.stringify(doc, null, 1) + "\n");
}

module.exports = { check, run, markdown, buildsOf };

if (require.main === module) {
  const args = process.argv.slice(2);
  const file = args.find((a) => !a.startsWith("--"));
  if (!file) { console.error("node builds-1-0-import.cjs <builds.json> [--schreiben] [--bericht bericht.md]"); process.exit(2); }
  const out = run(file);
  const md = markdown(out, read(path.join(DATA, "passivbaum.json")).stand);
  const bi = args.indexOf("--bericht");
  if (bi >= 0 && args[bi + 1]) fs.writeFileSync(args[bi + 1], md);
  console.log(md);
  if (!out.ok) { console.log("NICHT übernommen – erst die Fehler beheben."); process.exit(1); }
  if (args.includes("--schreiben")) { write(out.list); console.log(`Übernommen: ${out.list.length} Build(s) in build-1-0.json (vorschau).`); }
  else console.log("Alles ok. Mit --schreiben übernehmen.");
}
