// loyd.gg Overlay 2.1.39 – our own area sketches for act 1 (format "loyd-poe2-karten", field `skizze`).
// Drawn here by hand as numbers (no picture taken from anywhere). North is up, as on the game's map.
// Facts: Loyd's own game (Clearfell, Grelwood), poe2db.tw act pages (shapes, bosses, side areas),
// the text hints of github.com/nicolasbagatello/poe2-helper (data/zones.json: where the boss, the
// waypoint and the exits lie; its pictures not used). PoE2 builds each area anew: the sketch shows the
// way roughly. `node akt1.cjs ../../data/poe2/gebietskarten.json` writes them in.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
const fs = require("fs");
const r = (v) => Math.round(v * 10) / 10;
// A corridor of `w` around a line of points, as one closed outline.
function band(pts, w) {
  const L = [], R = [];
  for (let i = 0; i < pts.length; i++) {
    const a = pts[Math.max(0, i - 1)], b = pts[Math.min(pts.length - 1, i + 1)];
    const dx = b[0] - a[0], dy = b[1] - a[1], l = Math.hypot(dx, dy) || 1;
    const nx = (-dy / l) * w / 2, ny = (dx / l) * w / 2;
    L.push([r(pts[i][0] + nx), r(pts[i][1] + ny)]); R.push([r(pts[i][0] - nx), r(pts[i][1] - ny)]);
  }
  const all = [...L, ...R.reverse()].map((p) => p.map((v) => Math.min(Math.max(v, 2), p === undefined ? 0 : 278)));
  return "M" + all.map((p) => `${Math.min(Math.max(p[0], 2), 278)} ${Math.min(Math.max(p[1], 2), 148)}`).join(" L") + " Z";
}
const line = (pts) => "M" + pts.map((p) => `${p[0]} ${p[1]}`).join(" L");
const T = (de, en, fr) => ({ de, en, fr });
const START = T("Start", "Start", "Départ");
const P = (art, x, y, o = {}) => ({ nr: o.nr || 0, x, y, art, ...(o.to ? { gebiet: o.to } : {}), ...(o.t ? { text: o.t } : {}), ...(o.l ? { lage: o.l } : {}) });
const S = {};

// The Riverbank: one way along the river to the Bloated Miller, then on to the camp.
S["G1_1"] = { flaeche: [band([[16, 112], [70, 122], [120, 96], [175, 92], [215, 62], [250, 34], [266, 20]], 30)],
  wege: [line([[22, 112], [70, 120], [120, 95], [175, 90], [212, 64], [228, 52], [258, 22]])],
  punkte: [P("eingang", 22, 112, { t: START }), P("boss", 228, 52, { nr: 1, l: "l", t: T("Müller", "Miller", "Meunier") }),
    P("ausgang", 258, 22, { nr: 2, l: "l", to: "Clearfell Encampment", t: T("Lichtfall-Lager", "Encampment", "Campement") })] };

// Clearfell – compared with Loyd's own checkpoint map (karten-screenshots/Lichtfall.png; places
// taken over as numbers, the drawing is ours): three parts – a lobe top left, the middle, an arm on the
// right up to the exit to the Grelwood (right, upper half); entrance from the camp on the left; the
// waypoint and the Mud Burrow next to each other at the bottom, right of the middle; Beira north/north-east
// of the waypoint (poe2-helper).
const LF = (pts) => pts.map(([x, y]) => [Math.round((x - 160) * 0.185 + 5), Math.round((y - 110) * 0.1217 + 5)]);
const shape = (pts) => "M" + LF(pts).map((p) => p.join(" ")).join(" L") + " Z";
S["x1_clearfell"] = { flaeche: [
    shape([[170, 960], [480, 800], [540, 580], [700, 545], [900, 620], [1100, 700], [1230, 760], [1260, 1000], [1100, 1200], [880, 1250], [700, 1150], [600, 1000], [450, 1000], [200, 1050]]),
    shape([[430, 190], [800, 120], [1000, 240], [1000, 420], [850, 520], [700, 400], [600, 420], [440, 300]]),
    shape([[790, 440], [880, 450], [880, 600], [760, 600]]),
    shape([[1150, 500], [1370, 450], [1520, 600], [1540, 830], [1480, 950], [1520, 1080], [1420, 1140], [1250, 1020], [1300, 800], [1170, 700]])],
  wege: [line(LF([[260, 905], [600, 950], [850, 1060], [1025, 1095], [1180, 960], [1250, 820], [1320, 700], [1440, 570]]))],
  nebenwege: [line(LF([[1025, 1095], [1100, 1030]]))],
  punkte: [P("eingang", ...LF([[260, 905]])[0], { t: T("Lichtfall-Lager", "Encampment", "Campement") }), P("wegpunkt", ...LF([[1025, 1095]])[0]),
    P("neben", ...LF([[1100, 1030]])[0], { l: "u", to: "Mud Burrow", t: T("Schlammgrube", "Mud Burrow", "Tanière boueuse") }),
    P("boss", ...LF([[1250, 820]])[0], { nr: 1, l: "r", t: T("Beira", "Beira", "Beira") }),
    P("ausgang", ...LF([[1440, 570]])[0], { nr: 2, l: "o", to: "The Grelwood", t: T("Der Grelwald", "The Grelwood", "Grelbois") })] };

// Mud Burrow: a narrow winding tunnel, a dead end; the Devourer (optional) at its end.
S["x1_mud_burrow"] = { flaeche: [band([[20, 22], [70, 40], [58, 82], [118, 96], [150, 60], [208, 70], [228, 112], [258, 124]], 22)],
  wege: [line([[22, 24], [70, 40], [58, 82], [118, 96], [150, 60], [208, 70], [228, 112], [254, 122]])],
  punkte: [P("eingang", 22, 24, { t: T("Lichtfall", "Clearfell", "Clairière") }), P("bossopt", 254, 122, { t: T("Verschlinger", "Devourer", "Dévoreur") })] };

// The Grelwood – compared with Loyd's own checkpoint map (karten-screenshots/Der-Grelwald.png): one
// large open field; entrance from Clearfell on the left; the waypoint in the lower left third (Tree of
// Souls); the Red Vale at the top, left of the middle; the Grim Tangle on the right; the Brambleghast
// mostly in the Red Vale's quarter (poe2-helper).
const GW = (pts) => pts.map(([x, y]) => [Math.round((x - 560) * 0.1406 + 5), Math.round((y - 70) * 0.111 + 5)]);
S["x1_grelwood"] = { flaeche: ["M" + GW([[560, 950], [880, 770], [1080, 720], [1230, 390], [1180, 120], [1300, 80], [1900, 90], [2300, 400], [2480, 800], [2250, 1100], [1700, 1300], [1250, 1330], [950, 1150], [850, 1050]]).map((p) => p.join(" ")).join(" L") + " Z"],
  // First the Red Vale (a dead end), then on through the Grim Tangle – both on the way.
  wege: [line(GW([[620, 975], [900, 960], [1200, 945], [1150, 620], [1270, 300], [1245, 100]])), line(GW([[1200, 945], [1640, 880], [2060, 860]]))],
  punkte: [P("eingang", ...GW([[620, 975]])[0], { t: START }), P("wegpunkt", ...GW([[1200, 945]])[0]),
    P("ausgang", ...GW([[1245, 100]])[0], { nr: 1, l: "r", to: "The Red Vale", t: T("Das Rote Tal", "The Red Vale", "Vallée rouge") }),
    P("bossopt", ...GW([[1450, 330]])[0], { l: "r", t: T("Dornengeist", "Brambleghast", "Phantasmagoronce") }),
    P("ausgang", ...GW([[2060, 860]])[0], { l: "o", to: "The Grim Tangle", t: T("Düsteres Dickicht", "The Grim Tangle", "Enchevêtrement") })] };

// The Red Vale: open, a dead end; three obelisks around a loop, the Rust King comes at the third.
S["x1_red_vale"] = { flaeche: ["M140 146 C 60 146, 14 118, 16 78 C 18 30, 80 10, 140 10 C 210 10, 266 36, 264 82 C 262 124, 214 146, 140 146 Z"],
  wege: [line([[140, 140], [70, 124], [42, 88], [70, 40], [140, 24], [210, 40], [236, 86]])],
  punkte: [P("eingang", 140, 140, { t: T("Grelwald", "Grelwood", "Grelbois") }), P("ziel", 42, 88), P("ziel", 140, 24),
    P("boss", 236, 86, { nr: 1, t: T("Rostkönig", "Rust King", "Roi de la Rouille") })] };

// The Grim Tangle: narrow and winding; away from the entrance it opens up – there the exit (and the
// optional Rotten Druid).
S["x1_grim_tangle"] = { flaeche: [band([[14, 110], [60, 96], [92, 120], [128, 86], [160, 96], [190, 70]], 22),
    "M180 72 C 182 30, 220 14, 250 18 C 274 22, 276 70, 262 96 C 246 124, 196 112, 180 72 Z"],
  wege: [line([[18, 110], [60, 96], [92, 118], [128, 86], [160, 96], [196, 70], [236, 50], [258, 30]])],
  punkte: [P("eingang", 18, 110, { t: T("Grelwald", "Grelwood", "Grelbois") }), P("bossopt", 232, 84, { t: T("Ervig", "Ervig", "Ervig") }),
    P("ausgang", 258, 30, { nr: 1, to: "Cemetery of the Eternals", t: T("Friedhof", "Cemetery", "Cimetière") })] };

// Cemetery of the Eternals: open; keep to one wall – one tomb often on the same wall as Lachlann's
// arena; both tombs first, then Lachlann, then on to the Hunting Grounds.
S["x1_cemetery"] = { flaeche: ["M12 80 C 12 34, 40 14, 90 14 L 230 14 C 262 14, 270 40, 270 72 C 270 118, 248 142, 200 142 L 70 142 C 30 142, 12 118, 12 80 Z"],
  wege: [line([[18, 80], [40, 36], [100, 24], [170, 22], [226, 34], [260, 58]])],
  nebenwege: [line([[170, 22], [190, 80], [170, 130]])],
  punkte: [P("eingang", 18, 80, { t: START }),
    P("neben", 100, 24, { to: "Mausoleum of the Praetor", t: T("Mausoleum", "Mausoleum", "Mausolée") }),
    P("neben", 170, 130, { to: "Tomb of the Consort", t: T("Grabmal", "Tomb", "Tombeau") }),
    P("boss", 226, 34, { nr: 1, l: "o", t: T("Lachlann", "Lachlann", "Lachlann") }),
    P("ausgang", 260, 58, { nr: 2, l: "l", to: "Hunting Grounds", t: T("Jagdgründe", "Hunting Grounds", "Terrains de chasse") })] };

// Tomb of the Consort: underground, a dead end; Asinia along the top.
S["x1_tomb_consort"] = { flaeche: [band([[140, 144], [140, 118], [80, 112], [76, 76], [180, 72], [196, 40], [150, 22]], 22)],
  wege: [line([[140, 140], [140, 118], [80, 112], [76, 76], [180, 72], [196, 40], [154, 24]])],
  punkte: [P("eingang", 140, 140, { t: T("Friedhof", "Cemetery", "Cimetière") }), P("boss", 154, 24, { nr: 1, t: T("Asinia", "Asinia", "Asinia") })] };

// Mausoleum of the Praetor: halls in a grid, a dead end; Draven's arena in the quarter opposite the entrance.
S["x1_mausoleum"] = { flaeche: [band([[16, 132], [80, 132], [80, 96], [140, 96], [140, 60], [200, 60], [200, 26], [258, 26]], 24),
    band([[80, 96], [80, 40], [140, 40]], 18), band([[140, 96], [210, 110], [250, 110]], 18)],
  wege: [line([[18, 132], [80, 132], [80, 96], [140, 96], [140, 60], [200, 60], [200, 26], [254, 26]])],
  punkte: [P("eingang", 18, 132, { t: T("Friedhof", "Cemetery", "Cimetière") }), P("boss", 254, 26, { nr: 1, t: T("Draven", "Draven", "Draven") })] };

// Hunting Grounds: open; follow the edges, not the middle – the places are in or near the corners
// (Freythorn, the Crowbell, the exit to the farmlands; which corner changes).
S["x1_hunting_grounds"] = { flaeche: ["M12 74 C 12 26, 44 12, 92 12 L 196 12 C 250 12, 270 34, 270 76 C 270 120, 248 142, 196 142 L 86 142 C 36 142, 12 122, 12 74 Z"],
  wege: [line([[22, 132], [20, 80], [30, 30], [140, 20], [244, 28], [258, 80], [250, 128]])],
  nebenwege: [line([[30, 30], [24, 20]])],
  punkte: [P("eingang", 22, 132, { t: START }),
    P("neben", 30, 26, { to: "Freythorn", t: T("Freydorn", "Freythorn", "Freyépine") }),
    P("bossopt", 244, 28, { nr: 1, t: T("Glockenkrähe", "Crowbell", "Clochebeau") }),
    P("ausgang", 250, 128, { nr: 2, to: "Ogham Farmlands", t: T("Ackerlande", "Farmlands", "Terres arables") })] };

// Freythorn: narrow wooden walkways in a loop, a dead end; three small ritual altars, the big one at
// the top – there the King in the Mists.
S["x1_freythorn"] = { flaeche: [band([[140, 144], [140, 120], [60, 112], [36, 70], [80, 30], [140, 20], [200, 30], [244, 70], [220, 112], [140, 120]], 18)],
  wege: [line([[140, 140], [140, 120], [60, 112], [36, 70], [80, 30], [140, 22], [200, 30], [244, 70], [220, 112], [146, 120]])],
  punkte: [P("eingang", 140, 140, { t: T("Jagdgründe", "Hunting Grounds", "Terrains de chasse") }), P("ziel", 36, 70), P("ziel", 244, 70), P("ziel", 92, 116),
    P("boss", 140, 22, { nr: 1, t: T("König", "King", "Roi") })] };

// Ogham Farmlands: open; the exit always on the wall opposite the entrance; Una's lute about the
// middle, behind a hut and a cart.
S["x1_ogham_farmlands"] = { flaeche: ["M12 78 C 12 30, 50 12, 100 12 L 190 12 C 244 12, 270 36, 270 78 C 270 122, 244 144, 190 144 L 96 144 C 44 144, 12 124, 12 78 Z"],
  wege: [line([[18, 78], [80, 70], [140, 80], [200, 86], [262, 78]])],
  punkte: [P("eingang", 18, 78, { t: START }), P("ziel", 140, 80, { nr: 1, l: "o", t: T("Laute", "Lute", "Luth") }),
    P("ausgang", 262, 78, { nr: 2, to: "Ogham Village", t: T("Dorf Ogham", "Ogham Village", "Village d'Ogham") })] };

// Ogham Village: from the entrance keep to the right-hand wall and go north to the Executioner; the
// way on to the ramparts.
S["x1_ogham_village"] = { flaeche: ["M40 146 L 40 40 C 40 18, 60 10, 90 10 L 220 10 C 252 10, 266 28, 266 54 L 266 146 Z"],
  wege: [line([[130, 140], [248, 130], [252, 70], [230, 36], [190, 22]])],
  punkte: [P("eingang", 130, 140, { t: START }), P("boss", 230, 36, { nr: 1, l: "u", t: T("Henker", "Executioner", "Bourreau") }),
    P("ausgang", 186, 20, { nr: 2, l: "l", to: "The Manor Ramparts", t: T("Festungsmauern", "Ramparts", "Remparts") })] };

// The Manor Ramparts: a U; from the waypoint go the other way round – down, along the bottom, up.
S["x1_manor_ramparts"] = { flaeche: [band([[30, 16], [30, 124], [140, 132], [250, 124], [250, 16]], 30)],
  wege: [line([[30, 22], [30, 122], [140, 130], [250, 122], [250, 26]])],
  punkte: [P("eingang", 30, 22, { t: START }), P("wegpunkt", 46, 34),
    P("ausgang", 250, 24, { nr: 1, to: "Ogham Manor", t: T("Herrenhaus", "Manor", "Manoir") })] };

// Ogham Manor: three floors (1 – 2 – 3 from left to right). Floor 1: north-east over the bridge, north to
// Candlemass (optional), south-east to the stairs. Floors 2 and 3: away from the entrance over a bridge;
// on 3 the lift to Count Geonor.
S["x1_ogham_manor"] = { flaeche: ["M6 14 L 88 14 L 88 140 L 6 140 Z", "M98 14 L 182 14 L 182 140 L 98 140 Z", "M192 14 L 274 14 L 274 140 L 192 140 Z"],
  wege: [line([[30, 118], [46, 96], [60, 70], [58, 40]]), line([[58, 40], [76, 70], [80, 124]]), line([[120, 118], [146, 74], [172, 26]]), line([[214, 118], [238, 74], [262, 30]])],
  punkte: [P("eingang", 30, 118, { l: "u", t: T("Etage 1", "Floor 1", "Étage 1") }), P("bossopt", 58, 40, { nr: 1, t: T("Lichtmess", "Candlemass", "Moultecierge") }),
    P("eingang", 120, 118, { l: "u", t: T("Etage 2", "Floor 2", "Étage 2") }), P("eingang", 214, 118, { l: "u", t: T("Etage 3", "Floor 3", "Étage 3") }),
    P("boss", 262, 30, { nr: 2, l: "l", t: T("Geonor", "Geonor", "Géonor") })] };

// Way sentences that now match the drawings (Loyd's game; poe2-helper text hints).
const WEG = {
  x1_clearfell: T("Verzweigt: vom Lager zum Wegpunkt unten, nach Nordosten zu Beira, der Ausgang liegt rechts.", "Branching: from the camp to the waypoint below, north-east to Beira, the exit is on the right.", "Ramifiée : du campement au point de passage en bas, au nord-est vers Beira, la sortie est à droite."),
  x1_grelwood: T("Große offene Fläche: Wegpunkt unten, das Rote Tal oben links, das Dickicht rechts.", "One large open field: waypoint below, the Red Vale top left, the Tangle to the right.", "Une grande zone ouverte : point de passage en bas, la Vallée rouge en haut à gauche, l’Enchevêtrement à droite."),
  x1_ogham_village: T("An der rechten Wand nach Norden zum Henker; dahinter die Festungsmauern.", "Keep to the right-hand wall, north to the Executioner; the ramparts behind him.", "Longe le mur de droite vers le nord jusqu’au Bourreau ; les remparts derrière lui."),
};
const file = process.argv[2];
const raw = fs.readFileSync(file, "utf8"), CR = raw.includes("\r\n");
const d = JSON.parse(raw);
let n = 0;
for (const a of d.gebiete) if (S[a.id]) { a.skizze = { ...S[a.id], von: "loyd.gg" }; if (WEG[a.id]) a.weg = WEG[a.id]; n++; }
if (n !== Object.keys(S).length) throw new Error(`only ${n} of ${Object.keys(S).length} areas found`);
d.version = 2;
d.stand = "2026-12-07";
const out = JSON.stringify(d, null, 1);
fs.writeFileSync(file, (CR ? out.replace(/\n/g, "\r\n") : out) + (raw.endsWith("\n") ? (CR ? "\r\n" : "\n") : ""));
console.log("sketches", n);
