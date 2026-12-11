// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.41: after the 1.0 launch – the German and French names we still only have in English,
// and the new base types for the loot filter.
//  - Classes and Ascendancies (Duelist, Shadow, Knight, Master at Arms, Assassin, Infiltrator) and
//    the gems 1.0 renamed (gemmen-1-0.json): German/French from poe2db.tw (the game's texts, the
//    same source as the passive names – ../passivbaum/names.mjs), one page each, with a pause.
//  - New base types: GGG's trade site list (official, English – filters always use English names)
//    against what our filter knows (filter-known.json); weapons by their kind word.
// Why not the game files themselves: they are packed (Oodle), reading them needs tools we do not
// ship, and we keep to official or already agreed sources.
//
//   node namen-1-0.mjs [--aus <dir>]          only look: namen-1-0.json, neue-basistypen.json
//   node namen-1-0.mjs --schreiben            and put them into our data (then: cargo test)
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const DATA = join(HERE, "..", "..", "data", "poe2");
const args = process.argv.slice(2);
const opt = (f) => { const i = args.indexOf(f); return i >= 0 ? args[i + 1] : null; };
const dir = opt("--aus") || join(HERE, "ausgabe-namen");
const read = (f) => JSON.parse(readFileSync(f, "utf8"));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const UA = { "User-Agent": "Mozilla/5.0 (loyd-overlay datenimport)" };

export const CLASSES = ["Duelist", "Shadow", "Knight", "Master at Arms", "Assassin", "Infiltrator"];

/** poe2db's page title in a language ("Ritter - PoE2DB" → "Ritter"); null when there is none. */
async function title(lang, en) {
  const slug = encodeURIComponent(en.replace(/ /g, "_")).replace(/%2C/g, ",");
  try {
    const r = await fetch(`https://poe2db.tw/${lang}/${slug}`, { headers: UA });
    const h = await r.text();
    const t = (/<title>([^<]*?) - PoE2DB/.exec(h) || [])[1];
    return r.ok && t ? t.replace(/&#0?39;|&apos;/g, "'").replace(/&amp;/g, "&").trim() : null;
  } catch {
    return null;
  }
}

/** The trade site's base types (English), all categories. */
async function tradeBases() {
  const r = await fetch("https://www.pathofexile.com/api/trade2/data/items", { headers: UA });
  if (!r.ok) throw new Error(`trade items ${r.status}`);
  const v = await r.json();
  const out = new Set();
  for (const g of v.result || []) for (const e of g.entries || []) if (e.type && !e.name) out.add(e.type);
  return [...out];
}

async function main() {
  mkdirSync(dir, { recursive: true });
  const g10 = read(join(DATA, "gemmen-1-0.json"));
  const want = [...CLASSES, ...Object.values(g10.umbenannt || {})];
  const outF = join(dir, "namen-1-0.json");
  const got = existsSync(outF) ? read(outF) : {};
  for (const en of want) {
    if (got[en] && got[en].de && got[en].fr) continue;
    const e = { ...(got[en] || {}) };
    for (const l of ["de", "fr", "us"]) {
      if (!e[l]) e[l] = await title(l, en);
      await sleep(400);
    }
    // Only a page of that very name counts (poe2db sends others to a search page).
    got[en] = e.us === en ? { de: e.de, fr: e.fr, us: e.us } : { de: null, fr: null, us: e.us };
    writeFileSync(outF, JSON.stringify(got, null, 1));
  }
  const known = new Set(read(join(DATA, "filter-known.json")).names || []);
  const fb = read(join(DATA, "filter-bases.json"));
  let neu = [];
  try {
    neu = (await tradeBases()).filter((n) => !known.has(n)).sort();
  } catch (e) {
    console.log("Handelsliste nicht erreichbar:", e.message);
  }
  const kinds = fb.weaponKinds || [];
  const weapons = {};
  for (const n of neu) {
    const k = kinds.slice().sort((a, b) => b.length - a.length).find((w) => new RegExp(`\\b${w}\\b`).test(n));
    if (k) (weapons[k] ||= []).push(n);
  }
  writeFileSync(join(dir, "neue-basistypen.json"), JSON.stringify({ alle: neu, waffen: weapons }, null, 1));
  const named = Object.entries(got).filter(([, e]) => e.de && e.fr);
  console.log(`Namen: ${named.length} von ${want.length} gefunden; neue Basistypen: ${neu.length} (Waffen: ${Object.values(weapons).flat().length}) → ${dir}`);
  if (!args.includes("--schreiben")) return;
  // Classes and Ascendancies: German/French into builds-extra.json (klassen).
  const extraF = join(DATA, "builds-extra.json");
  const extra = read(extraF);
  for (const en of CLASSES) if (got[en] && got[en].de && got[en].fr && extra.klassen[en]) Object.assign(extra.klassen[en], { de: got[en].de, fr: got[en].fr });
  writeFileSync(extraF, JSON.stringify(extra, null, 2) + "\n");
  // Renamed gems: their new names in German/French (gems10.rs shows them).
  g10.neueNamen = g10.neueNamen || {};
  for (const en of Object.values(g10.umbenannt || {})) if (got[en] && got[en].de && got[en].fr) g10.neueNamen[en] = { de: got[en].de, fr: got[en].fr };
  writeFileSync(join(DATA, "gemmen-1-0.json"), JSON.stringify(g10, null, 1) + "\n");
  // New weapon bases into the filter's lists, and every new name into what it knows.
  for (const [k, ns] of Object.entries(weapons)) fb.weapons[k] = [...new Set([...(fb.weapons[k] || []), ...ns])].sort();
  writeFileSync(join(DATA, "filter-bases.json"), JSON.stringify(fb, null, 1) + "\n");
  const fk = read(join(DATA, "filter-known.json"));
  fk.names = [...new Set([...(fk.names || []), ...neu])].sort();
  writeFileSync(join(DATA, "filter-known.json"), JSON.stringify(fk) + "\n");
  console.log("Geschrieben: builds-extra.json (Klassen), gemmen-1-0.json (neueNamen), filter-bases.json, filter-known.json. Jetzt: cargo test.");
}

main().catch((e) => {
  console.error("Abbruch:", e.message);
  process.exit(2);
});
