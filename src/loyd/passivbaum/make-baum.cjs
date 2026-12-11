// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
// 2.1.38: our passive tree file for the app (src/data/poe2/passivbaum.json):
// the main tree's nodes (place, kind, English name, links), the names that
// change by class, the Ascendancy nodes, and the official German/French names.
// From Path of Building PoE2 (src/TreeData/0_5/tree.json, exported from the
// game files, 0.5.5) and poe2db.tw (the game's German and French texts).
const fs = require('fs');
// 2.1.41: also from GGG's own export (datenimport/ggg-baum.cjs: x, y given) and with the
// version and source named: node make-baum.cjs tree.json namen-i18n.json out.json [stand] [quelle]
const [treeFile, i18nFile, out, standArg, quelleArg] = process.argv.slice(2);
const t = JSON.parse(fs.readFileSync(treeFile, 'utf8'));
const i18n = JSON.parse(fs.readFileSync(i18nFile, 'utf8'));
const N = t.nodes, G = t.groups, C = t.constants;
const main = (id) => N[id] && !N[id].ascendancyName && !N[id].isOnlyImage;
const starts = {};
for (const [id, n] of Object.entries(N)) for (const c of n.classesStart || []) starts[c] = +id;
const pos = (n) => {
  if (typeof n.x === "number" && typeof n.y === "number") return [Math.round(n.x), Math.round(n.y)];
  // The groups are counted from 1 in the nodes, from 0 in the list.
  const g = G[n.group - 1]; if (!g) return null;
  const r = C.orbitRadii[n.orbit] || 0;
  const a = (C.orbitAnglesByOrbit[n.orbit] || [0])[n.orbitIndex] || 0;
  return [Math.round(g.x + r * Math.sin(a)), Math.round(g.y - r * Math.cos(a))];
};
const kind = (n) => n.classesStart ? 5 : n.isJewelSocket ? 4 : n.isAttribute ? 3 : n.isKeystone ? 2 : n.isNotable ? 1 : 0;
const knoten = {}, optionen = {}, aszendenz = {}, varianten = {}, aszendenzVarianten = {}, wahl = {};
for (const [id, n] of Object.entries(N)) {
  // 2.1.43: what you choose at a point: an effect ({ effect, en }) or one of its option points ({ id, en }).
  if (n.choices) wahl[id] = n.choices.map((c) => ({ effect: c.effect, en: c.en }));
  if (n.choiceParent) (wahl[n.choiceParent] ||= []).push({ id: +id, en: n.name });
  if (n.ascendancyName) {
    if (n.name && !n.isAscendancyStart) aszendenz[id] = [n.ascendancyName, n.name];
    // 2.1.42: an Ascendancy built on another one's points with some of them changed (Abyssal Lich → Lich).
    for (const [a, o] of Object.entries(n.ascOptions || {})) {
      const v = (aszendenzVarianten[a] ||= { basis: n.ascendancyName, namen: {} });
      v.namen[id] = o.name;
    }
    continue;
  }
  if (!main(id)) continue;
  const p = pos(n); if (!p) continue;
  knoten[id] = [...p, kind(n), n.name, []];
  if (n.options) optionen[id] = Object.fromEntries(Object.entries(n.options).map(([c, o]) => [c, o.name]));
  // 2.1.42: the class variant's own picture (GGG's export), as loyd.gg names its pictures.
  for (const [c, o] of Object.entries(n.options || {})) if (o.icon) (varianten[id] ||= {})[c] = o.icon;
}
// Links, each once (on the lower id; the game lists a link on one side only).
for (const [id, n] of Object.entries(N)) for (const c of n.connections || []) {
  const [a, b] = [Math.min(+id, c.id), Math.max(+id, c.id)];
  if (a !== b && knoten[a] && knoten[b] && !knoten[a][4].includes(b)) knoten[a][4].push(b);
}
// Names: [German, French] only where poe2db gave a passive page in both.
const namen = {};
for (const [en, e] of Object.entries(i18n)) {
  if (e.de && e.fr && e.dePassive && e.frPassive && e.us === en) namen[en] = [e.de, e.fr];
}
const warum = {
  'Witch:51184': { de: 'Mehr Zauber- und Diener-Schaden, Intelligenz', en: 'More spell and minion damage, intelligence', fr: 'Plus de dégâts des sorts et des créatures, intelligence' },
  'Witch:3823': { de: 'Mehr Diener-Schaden und Diener-Tempo', en: 'More minion damage and minion speed', fr: 'Plus de dégâts et de vitesse des créatures' },
  'Witch:64046': { de: 'Mehr Chaosschaden und längere Wirkungsdauer', en: 'More chaos damage and longer skill duration', fr: 'Plus de dégâts de chaos et de durée des compétences' },
  'Huntress:28992': { de: 'Mehr Angriffstempo, Flächenwirkung und Geschick', en: 'More attack speed, area of effect and dexterity', fr: 'Plus de vitesse d’attaque, de zone d’effet et de dextérité' },
  'Huntress:42781': { de: 'Mehr Nah- und Projektilschaden, wenn du beides abwechselst', en: 'More melee and projectile damage when you alternate', fr: 'Plus de dégâts de mêlée et de projectiles en alternant' },
  'Druid:6898': { de: 'Mehr Schaden, Zusatzschaden eines Elements, Stärke und Intelligenz', en: 'More damage, extra damage of an element, strength and intelligence', fr: 'Plus de dégâts, dégâts supplémentaires d’un élément, force et intelligence' },
  // 2.1.42: as in 1.0 (no critical damage any more; physical damage instead of critical hits).
  'Druid:64299': { de: 'Mehr Schaden und Flächenschaden', en: 'More damage and area damage', fr: 'Plus de dégâts et de dégâts de zone' },
  'Druid:18465': { de: 'Mehr physischer Schaden und Tempo in Tiergestalt', en: 'More physical damage and speed while shapeshifted', fr: 'Plus de dégâts physiques et de vitesse en forme animale' },
  'Druid:28950': { de: 'Mehr Rüstung, auch gegen Elementarschaden; Energieschild lädt früher', en: 'More armour, also against elemental damage; energy shield recharges sooner', fr: 'Plus d’armure, aussi contre les dégâts élémentaires ; bouclier d’énergie plus tôt' },
};
const doc = {
  format: 'loyd-poe2-baum', version: 1, stand: standArg || '0.5.5',
  quelle: quelleArg || 'Path of Building PoE2, src/TreeData/0_5/tree.json (aus den Spieldateien); deutsche und französische Namen: poe2db.tw (Spieltexte). Stand 0.5 – mit 1.0 neu erzeugen.',
  hinweis: 'knoten: id → [x, y, art (0 klein, 1 bedeutend, 2 Schlüssel, 3 Attribut, 4 Juwel, 5 Start), englischer Name, Verbindungen zu höheren ids]. optionen: Namen je Klasse. namen: englisch → [deutsch, französisch].',
  starts, knoten, optionen, aszendenz, namen, warum, varianten, aszendenzVarianten, wahl,
};
fs.writeFileSync(out, JSON.stringify(doc));
console.log('nodes', Object.keys(knoten).length, 'options', Object.keys(optionen).length, 'asc', Object.keys(aszendenz).length, 'names', Object.keys(namen).length, 'bytes', fs.statSync(out).size);
