// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
// 2.1.38: the builds' passive points against the game's tree (PoB PoE2 export 0.5.5).
const fs = require('fs');
const [treeFile, buildsFile, outFile] = process.argv.slice(2);
const t = JSON.parse(fs.readFileSync(treeFile, 'utf8'));
const B = JSON.parse(fs.readFileSync(buildsFile, 'utf8'));
const N = t.nodes;
const clsName = { warrior: 'Warrior', ranger: 'Ranger', huntress: 'Huntress', mercenary: 'Mercenary', monk: 'Monk', witch: 'Witch', sorceress: 'Sorceress', druid: 'Druid' };
const startOf = {};
for (const [id, n] of Object.entries(N)) for (const c of n.classesStart || []) startOf[c] = +id;
const main = (id) => N[id] && !N[id].ascendancyName && !N[id].isOnlyImage;
const adj = new Map();
const link = (a, b) => { if (!adj.has(a)) adj.set(a, new Set()); adj.get(a).add(b); };
for (const [id, n] of Object.entries(N)) {
  if (!main(id)) continue;
  for (const c of n.connections || []) if (main(c.id)) { link(+id, c.id); link(c.id, +id); }
}
const starts = new Set(Object.values(startOf));
const nameFor = (id, cls) => { const n = N[id]; return (n.options && n.options[cls] && n.options[cls].name) || n.name; };
function bfs(from, target) {
  const prev = new Map(); const q = [...from]; for (const f of from) prev.set(f, null);
  while (q.length) {
    const x = q.shift(); if (x === target) break;
    for (const y of adj.get(x) || []) {
      if (prev.has(y)) continue;
      if (starts.has(y) && y !== target) continue;
      prev.set(y, x); q.push(y);
    }
  }
  if (!prev.has(target)) return null;
  const p = []; for (let x = target; x !== null && !from.has(x); x = prev.get(x)) p.unshift(x);
  return p;
}
const report = { builds: [] };
for (const b of B.builds) {
  const cls = clsName[b.cls];
  const start = startOf[cls];
  const targets = (b.passivWeg || []).flatMap((s) => s.knoten || []).sort((a, c) => a.punkt - c.punkt);
  const have = new Set([start]);
  const path = [];
  const issues = [];
  for (const k of targets) {
    const id = +k.id;
    if (!N[id]) { issues.push(`id ${id} (${k.en}) not in tree`); continue; }
    if (!main(id)) { issues.push(`id ${id} (${k.en}) not on main tree`); continue; }
    const real = nameFor(id, cls);
    if (real !== k.en) issues.push(`id ${id}: build says "${k.en}", game says "${real}"`);
    if (have.has(id)) continue;
    const p = bfs(have, id);
    if (!p) { issues.push(`no way to ${id} ${real}`); continue; }
    for (const x of p) { have.add(x); path.push({ id: x, name: nameFor(x, cls), target: x === id, notable: !!N[x].isNotable, keystone: !!N[x].isKeystone, attr: !!N[x].isAttribute }); }
  }
  // Ascendancy nodes by name
  const ascName = b.asc.en;
  const ascNodes = Object.values(N).filter((n) => n.ascendancyName === ascName).map((n) => n.name);
  for (const a of b.aszendenzWeg || []) {
    const en = (a.knoten || a.node || a).en || (a.name && a.name.en);
    if (en && !ascNodes.includes(en)) issues.push(`ascendancy node "${en}" not in ${ascName}`);
  }
  report.builds.push({ slug: b.slug, cls, start, targets: targets.length, points: path.length, total: b.passivPunkte, issues, path: path.map((p) => `${p.id}${p.target ? '*' : ''}:${p.name}`) });
}
fs.writeFileSync(outFile, JSON.stringify(report, null, 1));
for (const r of report.builds) console.log(r.slug, r.cls, 'targets', r.targets, 'path', r.points, 'of', r.total, '\n  ' + r.issues.join('\n  '));
