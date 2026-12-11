// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// 2.1.41: GGG's own passive tree export (github.com/grindinggear/poe2-skilltree-export, data.json)
// in the shape our tree scripts read (make-baum.cjs, make-ids.cjs – before: Path of Building's
// tree.json): nodes with place, kind, English name, the game's id (stringId), links, the
// Ascendancy, the class starts and the names that change by class. Nothing else is taken.
//
//   node ggg-baum.cjs <data.json> <tree.json>
const fs = require("fs");

/** GGG's markup in names and stats: "[Jewel] Socket" → "Jewel Socket", "[Minion|Minions]" → "Minions". */
function plain(s) {
  return typeof s === "string" ? s.replace(/\[([^\]|]*)\|([^\]]*)\]/g, "$2").replace(/\[([^\]]*)\]/g, "$1") : s;
}

function convert(g) {
  const classNames = (g.classes || []).map((c) => c.name);
  const ascName = {};
  for (const c of g.classes || []) for (const a of c.ascendancies || []) if (a.id) ascName[a.id] = a.name || a.id;
  const nodes = {};
  for (const [k, n] of Object.entries(g.nodes || {})) {
    // Masteries are pictures only; the root has no place.
    if (n.isMastery || typeof n.x !== "number") continue;
    const links = [...(n.out || []), ...(n.in || [])].map((x) => ({ id: +x }));
    const out = { skill: n.skill, name: plain(n.name), stringId: n.id, x: n.x, y: n.y, group: n.group, orbit: n.orbit, orbitIndex: n.orbitIndex, connections: links, stats: (n.stats || []).map(plain) };
    if (n.isNotable) out.isNotable = true;
    if (n.isKeystone) out.isKeystone = true;
    if (n.isJewelSocket) out.isJewelSocket = true;
    // An attribute point: you pick Strength, Dexterity or Intelligence (as Path of Building lists it).
    if (n.isGenericAttribute) {
      out.isAttribute = true;
      out.options = { 0: { name: "Strength" }, 1: { name: "Dexterity" }, 2: { name: "Intelligence" } };
    }
    if (n.ascendancyId) out.ascendancyName = ascName[n.ascendancyId] || n.ascendancyId;
    if (n.isAscendancyStart) out.isAscendancyStart = true;
    if (Array.isArray(n.classStartIndex)) out.classesStart = n.classStartIndex.map((i) => classNames[i]).filter(Boolean);
    // 2.1.43: a point where you choose one of several (Lessons in War: a skill; Traditions of Combat: a point).
    if (Array.isArray(n.variantEffects) && n.variantEffects.length) {
      out.choices = n.variantEffects.map((e) => ({ effect: e.effect, en: plain(e.grantedSkill ? e.grantedSkill.typeLine : e.name || (e.stats || []).join(" / ")) }));
    }
    if (n.isMultipleChoiceOption && n.multipleChoiceParent != null) out.choiceParent = String(n.multipleChoiceParent);
    nodes[k] = out;
  }
  // The names that change by class ("Raw Power" is the witch's "Raw Destruction").
  for (const c of g.classes || []) {
    for (const [base, over] of Object.entries(c.overridePairs || {})) {
      const o = (g.skillOverrides || {})[over];
      if (nodes[base] && o) (nodes[base].options ||= {})[c.name] = { id: o.skill, name: plain(o.name), stats: (o.stats || []).map(plain), icon: iconName(o.icon) };
    }
    // 2.1.42: an Ascendancy that changes another's points (1.0: the Abyssal Lich is the Lich with 13 other points).
    for (const a of c.ascendancies || []) {
      for (const [base, over] of Object.entries(a.overridePairs || {})) {
        const o = (g.skillOverrides || {})[over];
        if (nodes[base] && o) (nodes[base].ascOptions ||= {})[a.name || a.id] = { id: o.skill, name: plain(o.name), stats: (o.stats || []).map(plain), icon: iconName(o.icon) };
      }
    }
  }
  const classes = (g.classes || []).map((c) => ({
    name: c.name,
    ascendancies: (c.ascendancies || []).filter((a) => a.name).map((a) => ({ id: a.name, name: a.name, internalId: a.id })),
  }));
  return { tree: g.tree, quelle: "grindinggear/poe2-skilltree-export", classes, nodes };
}

/** 2.1.42: a picture's name as loyd.gg keeps it ("Art/…/LethalAssault.png" → "lethalassault"). */
function iconName(p) {
  return p ? String(p).split("/").pop().replace(/\.png$/i, "").toLowerCase() : "";
}

module.exports = { convert, plain, iconName };

if (require.main === module) {
  const [inFile, outFile] = process.argv.slice(2);
  if (!inFile || !outFile) {
    console.error("node ggg-baum.cjs <data.json> <tree.json>");
    process.exit(2);
  }
  const t = convert(JSON.parse(fs.readFileSync(inFile, "utf8")));
  fs.writeFileSync(outFile, JSON.stringify(t));
  const n = Object.values(t.nodes);
  console.log("nodes", n.length, "asc", n.filter((x) => x.ascendancyName).length, "options", n.filter((x) => x.options).length, "classes", t.classes.length);
}
