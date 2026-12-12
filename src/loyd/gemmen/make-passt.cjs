// loyd.gg Overlay – which support fits which skill in 1.0 (2.1.47).
// node make-passt.cjs <PoB src/Data dir> <out gemmen-passt-1-0.json> "<stand>"
// Reads only facts from the game data (Path of Building PoE2): the skill types of every skill gem
// (`skillTypes`, `minionSkillTypes`) and the rule of every support (`requireSkillTypes`,
// `excludeSkillTypes`, RPN with OR/AND/NOT), as PoB's calcLib.canGrantedEffectSupportActiveSkill
// uses them. The app (fits.rs) answers "passt / passt nicht" from this file.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
const fs = require("fs");
const path = require("path");
const [dir, out, stand] = process.argv.slice(2);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8");

// SkillType number → name (Global.lua: SkillType = { Attack = 1, ... }).
const glob = read("Global.lua");
const st = glob.slice(glob.indexOf("SkillType = {"));
const typeBlock = st.slice(0, st.indexOf("\n}"));
const TYPES = new Set([...typeBlock.matchAll(/\n\t(\w+) = \d+/g)].map((m) => m[1]));

// Every skill / support (Skills/*.lua): skills["Id"] = { ... }.
const skills = {};
for (const f of fs.readdirSync(path.join(dir, "Skills")).filter((f) => f.endsWith(".lua"))) {
  const src = fs.readFileSync(path.join(dir, "Skills", f), "utf8");
  const parts = src.split(/\nskills\["/).slice(1);
  for (const p of parts) {
    const id = p.slice(0, p.indexOf('"'));
    const head = p.slice(0, Math.max(p.indexOf("\n\tlevels = {"), 0) || p.length);
    const list = (key) => {
      const m = head.match(new RegExp("\\n\\t" + key + " = \\{([^}]*)\\}"));
      if (!m) return [];
      // { [SkillType.X] = true, ... } or { SkillType.X, SkillType.OR, ... }
      return [...m[1].matchAll(/SkillType\.(\w+)\]?( = (true|false))?/g)].filter((x) => x[3] !== "false").map((x) => x[1]);
    };
    const flag = (key) => new RegExp("\\n\\t" + key + " = true").test(head);
    skills[id] = {
      support: flag("support"),
      t: list("skillTypes"),
      m: list("minionSkillTypes"),
      req: list("requireSkillTypes"),
      ex: list("excludeSkillTypes"),
      noMinion: flag("ignoreMinionTypes"),
      cannot: flag("cannotBeSupported"),
    };
    for (const x of [...skills[id].t, ...skills[id].req, ...skills[id].ex]) {
      if (!TYPES.has(x)) throw new Error(`unknown SkillType ${x} in ${id}`);
    }
  }
}

// Gems.lua: name → granted effects.
const gemsSrc = read("Gems.lua");
const gems = {};
const supports = {};
// 2.1.47: what each gem asks of the attributes (reqStr/reqDex/reqInt, weights in %), for the attribute points.
const attrs = {};
const re = /\n\t\["[^"]+"\] = \{([\s\S]*?)\n\t\},/g;
let m;
while ((m = re.exec(gemsSrc))) {
  const body = m[1];
  const name = (body.match(/\n\t\tname = "([^"]+)"/) || [])[1];
  if (!name) continue;
  const ids = [...body.matchAll(/\n\t\t(?:grantedEffectId|additionalGrantedEffectId\d*) = "([^"]+)"/g)].map((x) => x[1]);
  const isSupport = /\n\t\t\tsupport = true/.test(body);
  const req = ["reqStr", "reqDex", "reqInt"].map((k) => +((body.match(new RegExp("\\n\\t\\t" + k + " = (\\d+)")) || [])[1] || 0));
  if (req.some((x) => x > 0)) attrs[name] ||= req;
  for (const id of ids) {
    const s = skills[id];
    if (!s) continue;
    if (isSupport && s.support) {
      supports[name] ||= { req: s.req, ex: s.ex, ...(s.noMinion ? { noMinion: true } : {}) };
    } else if (!s.support) {
      (gems[name] ||= []);
      const e = { t: s.t, ...(s.m.length ? { m: s.m } : {}), ...(s.cannot ? { cannot: true } : {}) };
      if (!gems[name].some((x) => JSON.stringify(x) === JSON.stringify(e))) gems[name].push(e);
    }
  }
}
const sorted = (o) => Object.fromEntries(Object.keys(o).sort().map((k) => [k, o[k]]));
const doc = {
  format: "loyd-poe2-gemmen-passt",
  version: 1,
  stand: stand || "1.0",
  quelle: "Path of Building PoE2 (src/Data/Gems.lua, src/Data/Skills/*.lua) – Spieldaten, nur Tatsachen",
  hinweisAttribute: "attribute: [Stärke, Geschick, Intelligenz] – Anteile in %, wie Gems.lua reqStr/reqDex/reqInt.",
  hinweis: "Fertigkeit: Liste der gewährten Effekte (t = skillTypes, m = minionSkillTypes). Unterstützung: req/ex = requireSkillTypes/excludeSkillTypes (umgekehrte polnische Notation mit OR/AND/NOT), wie PoB calcLib.canGrantedEffectSupportActiveSkill.",
  fertigkeiten: sorted(gems),
  unterstuetzungen: sorted(supports),
  attribute: sorted(attrs),
};
fs.writeFileSync(out, JSON.stringify(doc) + "\n");
console.log(`skills ${Object.keys(gems).length}, supports ${Object.keys(supports).length}, ${fs.statSync(out).size} bytes`);
