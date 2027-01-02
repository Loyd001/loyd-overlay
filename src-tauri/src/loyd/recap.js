// loyd.gg Overlay — the session recap as a picture (panel.html, mode=recap).
// Two formats: "story" 1080×1920 (TikTok, Instagram) and "discord" 1080×1350.
// Only what looks good: no bare zeros. Pictures are bundled
// (/poe2/img/…, © Grinding Gear Games via loyd.gg).
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.
window.LoydRecap = (function () {
  const RT = {
    de: { maps: "{n} Karten gelaufen · Ø {avg}", maps1: "1 Karte gelaufen", now: "Stufe {l} · Akt {a} · {d} von {t} erledigt", nowShort: "Stufe {l} · Akt {a}", perHour: "Ø {n} Stufen pro Stunde", find: "Bester Fund: {n}", findPrice: "meist ~{p}", loyd: "Schneller als Loyd in Akt {n}!", levels: "+{n} Stufen ({a} → {b})", best: "Neue Bestzeit Akt {n}: {t}", act: "Akt {n} geschafft in {t}", beaten: "{b} besiegt", reached: "Boss erreicht: {b}",
      learned: "+{p} Passivpunkte", gems: "{g} neue Gemmen", asc: "Aszendenz geholt!", areas: "{n} Gebiete", area1: "1 Gebiet", clean: "0 Tode – sauber!", deaths: "{n} Tode", death1: "1 Tod",
      time: "{t} gespielt", min: "{n} Min", hours: "{h}:{m} h", app: "Mit der loyd.gg App", actName: "Akt {n}",
      say: { best: ["Bester Lauf bisher!", "Neue Bestzeit – sauber!", "Schneller als je zuvor!"], asc: ["Aufgestiegen – jetzt geht’s los!", "Aszendenz geholt. Power-Up!"],
        clean: ["Ohne einen Tod durch {act}", "Kein einziger Tod – sauber gespielt!", "Heute unsterblich."], grind: ["Grind-Session: +{n} Stufen", "+{n} Stufen – läuft!"],
        act: ["{act} erledigt – weiter geht’s!", "{act} abgehakt!"], boss: ["{boss} hatte keine Chance.", "{boss}? Erledigt."], any: ["Jede Runde zählt.", "Gute Session!", "Weiter so!"] } },
    en: { maps: "{n} maps run · avg {avg}", maps1: "1 map run", now: "Level {l} · Act {a} · {d} of {t} done", nowShort: "Level {l} · Act {a}", perHour: "Ø {n} levels per hour", find: "Best find: {n}", findPrice: "mostly ~{p}", loyd: "Faster than Loyd in Act {n}!", levels: "+{n} levels ({a} → {b})", best: "New best act {n}: {t}", act: "Act {n} done in {t}", beaten: "{b} defeated", reached: "Boss reached: {b}",
      learned: "+{p} passive points", gems: "{g} new gems", asc: "Ascendancy unlocked!", areas: "{n} areas", area1: "1 area", clean: "0 deaths – clean!", deaths: "{n} deaths", death1: "1 death",
      time: "{t} played", min: "{n} min", hours: "{h}:{m} h", app: "With the loyd.gg app", actName: "Act {n}",
      say: { best: ["Best run so far!", "New best time – clean!", "Faster than ever!"], asc: ["Ascended – now it begins!", "Ascendancy unlocked. Power up!"],
        clean: ["Through {act} without a single death", "Not one death – clean run!", "Immortal today."], grind: ["Grind session: +{n} levels", "+{n} levels – on a roll!"],
        act: ["{act} done – onwards!", "{act} cleared!"], boss: ["{boss} never stood a chance.", "{boss}? Done."], any: ["Every run counts.", "Good session!", "Keep going!"] } },
    fr: { maps: "{n} cartes faites · moy. {avg}", maps1: "1 carte faite", now: "Niveau {l} · Acte {a} · {d} sur {t} faits", nowShort: "Niveau {l} · Acte {a}", perHour: "Ø {n} niveaux par heure", find: "Meilleure trouvaille : {n}", findPrice: "souvent ~{p}", loyd: "Plus rapide que Loyd à l’acte {n} !", levels: "+{n} niveaux ({a} → {b})", best: "Nouveau record acte {n} : {t}", act: "Acte {n} terminé en {t}", beaten: "{b} vaincu", reached: "Boss atteint : {b}",
      learned: "+{p} points passifs", gems: "{g} nouvelles gemmes", asc: "Ascendance obtenue !", areas: "{n} zones", area1: "1 zone", clean: "0 mort – propre !", deaths: "{n} morts", death1: "1 mort",
      time: "{t} de jeu", min: "{n} min", hours: "{h} h {m}", app: "Avec l’appli loyd.gg", actName: "Acte {n}",
      say: { best: ["Meilleure partie à ce jour !", "Nouveau record – propre !", "Plus rapide que jamais !"], asc: ["Ascendance – ça commence !", "Ascendance obtenue. Power-up !"],
        clean: ["{act} sans une seule mort", "Pas une seule mort – propre !", "Immortel aujourd’hui."], grind: ["Session farm : +{n} niveaux", "+{n} niveaux – ça roule !"],
        act: ["{act} terminé – on continue !", "{act} bouclé !"], boss: ["{boss} n’avait aucune chance.", "{boss} ? Réglé."], any: ["Chaque partie compte.", "Belle session !", "Continue comme ça !"] } },
  };
  const f = (s, o) => s.replace(/\{(\w+)\}/g, (_, k) => (o[k] ?? ""));
  const dur = (ms, t) => { const m = Math.max(1, Math.round(ms / 60000)); return m >= 60 ? f(t.hours, { h: Math.floor(m / 60), m: String(m % 60).padStart(2, "0") }) : f(t.min, { n: m }); };
  const clock = (ms) => { const s = Math.round(ms / 1000), h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = s % 60; return (h ? `${h}:${String(m).padStart(2, "0")}` : `${m}`) + `:${String(x).padStart(2, "0")}`; };
  const act = (n) => (n > 10 ? n - 10 : n);

  /** The lines worth showing, best first: [icon, text]. */
  function lines(r, t) {
    const out = [];
    const up = (r.levelTo || 0) - (r.levelFrom || 0);
    for (const a of r.acts || []) out.push(a.best ? ["🏆", f(t.best, { n: act(a.act), t: clock(a.ms) }), true] : ["✅", f(t.act, { n: act(a.act), t: clock(a.ms) })]);
    for (const n of r.beatLoyd || []) out.push(["🔥", f(t.loyd, { n }), true]);
    if (r.asc) out.push(["✨", t.asc, true]);
    // The dearest item priced in the session (2.1.26), only with a price.
    // Two lines (TEST-18: cut off): the item, under it its price.
    if (r.bestFind && r.bestFind.name && r.bestFind.amount) out.push(["💎", f(t.find, { n: r.bestFind.name }), true, f(t.findPrice, { p: `${Number(r.bestFind.amount).toLocaleString(r.lang || "de", { maximumFractionDigits: 1 })} ${r.bestFind.currency || ""}`.trim() })]);
    // Endgame (2.1.31): the maps of the session.
    const mp = r.maps;
    if (mp && mp.count > 0) out.push(["🗺️", mp.count === 1 ? t.maps1 : f(t.maps, { n: mp.count, avg: mp.avgMs ? clock(mp.avgMs) : "–" }), true]);
    // Always where you are now (TEST-16: a short round looked empty).
    const now = r.now || (r.levelTo ? { level: r.levelTo, act: r.act || 1 } : null);
    if (now && now.level) out.push(["📍", now.total ? f(t.now, { l: now.level, a: now.act || 1, d: now.done, t: now.total }) : f(t.nowShort, { l: now.level, a: now.act || 1 })]);
    if (up > 0) out.push(["⬆️", f(t.levels, { n: up, a: r.levelFrom, b: r.levelTo })]);
    if (r.perHour) out.push(["⚡", f(t.perHour, { n: Number(r.perHour).toLocaleString(r.lang || "de", { maximumFractionDigits: 1 }) })]);
    for (const b of (r.bosses || []).slice(0, 3)) out.push(b.beaten ? ["👑", f(t.beaten, { b: b.name })] : ["⚔️", f(t.reached, { b: b.name })]);
    const learn = [r.points > 0 ? f(t.learned, { p: r.points }) : "", r.gems > 0 ? f(t.gems, { g: r.gems }) : ""].filter(Boolean).join(" · ");
    if (learn) out.push(["🧠", learn]);
    for (const m of (r.milestones || []).filter((m) => m.startsWith("⭐")).slice(0, 2)) out.push(["⭐", m.replace(/^⭐\s*/, "")]);
    if (r.areas > 0) out.push(["🗺️", r.areas === 1 ? t.area1 : f(t.areas, { n: r.areas })]);
    // "0 Tode" only when the saying does not already say it (TEST-18).
    if (r.deaths === 0) { if ((r.minutes >= 10 || r.areas >= 3) && !cleanSaid(r)) out.push(["💀", t.clean]); } else out.push(["💀", r.deaths === 1 ? t.death1 : f(t.deaths, { n: r.deaths })]);
    if (r.minutes >= 1) out.push(["⏱️", f(t.time, { t: dur(r.minutes * 60000, t) })]);
    return out;
  }

  /** The saying is the "no death" one. */
  function cleanSaid(r) {
    const up = (r.levelTo || 0) - (r.levelFrom || 0);
    return !(r.acts || []).some((a) => a.best) && !r.asc && r.deaths === 0 && (r.minutes >= 15 || up >= 3);
  }

  /** One saying for the session, a different one now and then. */
  function saying(r, t) {
    const pick = (list, o) => f(list[Math.floor((r.at || 0) / 1000) % list.length], o || {});
    const up = (r.levelTo || 0) - (r.levelFrom || 0), best = (r.acts || []).find((a) => a.best), done = (r.acts || []).slice(-1)[0];
    const beaten = (r.bosses || []).find((b) => b.beaten);
    if (best) return pick(t.say.best);
    if (r.asc) return pick(t.say.asc);
    // 2.3.3: "through Act X without a death" only when that act was finished in this session.
    if (r.deaths === 0 && (r.minutes >= 15 || up >= 3)) return done ? pick(t.say.clean, { act: f(t.actName, { n: act(done.act) }) }) : pick(t.say.clean.slice(1));
    if (up >= 5) return pick(t.say.grind, { n: up });
    if (done) return pick(t.say.act, { act: f(t.actName, { n: act(done.act) }) });
    if (beaten) return pick(t.say.boss, { boss: beaten.name });
    return pick(t.say.any);
  }

  const load = (src) => new Promise((ok) => { if (!src) return ok(null); const i = new Image(); i.onload = () => ok(i); i.onerror = () => ok(null); i.src = src; });

  function wrap(g, text, max) {
    const words = text.split(" "), out = [];
    let line = "";
    for (const w of words) { const next = line ? line + " " + w : w; if (g.measureText(next).width > max && line) { out.push(line); line = w; } else line = next; }
    if (line) out.push(line);
    return out;
  }

  /** The picture: "story" (9:16) or "discord" (4:5). */
  async function draw(r, lang, format) {
    const t = RT[lang] || RT.de, story = format !== "discord";
    const W = 1080, H = story ? 1920 : 1350;
    const c = document.createElement("canvas"); c.width = W; c.height = H;
    const g = c.getContext("2d");
    try { await document.fonts.load('700 80px "Cormorant Garamond"'); } catch {}
    const actNo = Math.min(4, Math.max(1, r.act || 1));
    const [bg, face] = await Promise.all([
      load(`/poe2/img/bg/a${actNo}-1280.webp`),
      load(r.img && !r.base ? `/poe2/img/asc/${r.img}.webp` : r.clsImg ? `/poe2/img/klassen/${r.clsImg}.webp` : r.buildImg ? `/poe2/img/asc/${r.buildImg}.webp` : ""),
    ]);
    g.fillStyle = "#080b1d"; g.fillRect(0, 0, W, H);
    if (bg) { const s = Math.max(W / bg.width, H / bg.height), w = bg.width * s, h = bg.height * s; g.drawImage(bg, (W - w) / 2, (H - h) / 2, w, h); }
    const shade = g.createLinearGradient(0, 0, 0, H);
    // Lighter than before (TEST-16), the text keeps a shadow to stay readable.
    shade.addColorStop(0, "rgba(8,11,29,.25)"); shade.addColorStop(.35, "rgba(8,11,29,.55)"); shade.addColorStop(1, "rgba(5,6,15,.9)");
    g.fillStyle = shade; g.fillRect(0, 0, W, H);
    g.shadowColor = "rgba(0,0,0,.85)"; g.shadowBlur = 14;
    g.textAlign = "center";
    // What goes on it, then where (no empty half).
    const list = lines(r, t).slice(0, story ? 9 : 6);
    const say = saying(r, t);
    // Few lines: everything larger, so the picture is full, not empty.
    const few = list.length <= 3, k = few ? (story ? 1.3 : 1.15) : 1;
    const R = Math.round((story ? 150 : 105) * k), lineH = Math.round((story ? 92 : 78) * k);
    g.font = `700 ${story ? 66 : 54}px "Cormorant Garamond", Georgia, serif`;
    const sayLines = wrap(g, say, W - 160);
    const head = R * 2 + 40 + (story ? 100 : 84) + (r.build ? 60 : 0);
    const body = sayLines.length * (story ? 76 : 62) + 40 + list.length * lineH + list.filter((x) => x[3]).length * lineH * 0.6;
    const foot = story ? 190 : 150;
    let y = Math.max(story ? 110 : 60, (H - foot - head - body) / 2);
    // Portrait, name, build.
    const cx = W / 2, cy = y + R;
    g.save(); g.beginPath(); g.arc(cx, cy, R, 0, Math.PI * 2); g.closePath(); g.fillStyle = "rgba(26,31,74,.9)"; g.fill(); g.clip();
    if (face) g.drawImage(face, cx - R, cy - R, R * 2, R * 2);
    g.restore();
    g.lineWidth = 6; g.strokeStyle = "#f0c869"; g.beginPath(); g.arc(cx, cy, R, 0, Math.PI * 2); g.stroke();
    y += R * 2 + 40 + (story ? 76 : 62);
    g.fillStyle = "#eef1ff"; g.font = `700 ${story ? 88 : 72}px "Cormorant Garamond", Georgia, serif`;
    g.fillText(r.character || "", cx, y);
    if (r.build) { y += story ? 60 : 54; g.fillStyle = "#c9cff5"; g.font = `600 ${story ? 40 : 34}px Inter, "Segoe UI", sans-serif`; g.fillText(r.build, cx, y); }
    // The saying.
    y += story ? 110 : 84;
    g.fillStyle = "#f0c869"; g.font = `700 ${story ? 66 : 54}px "Cormorant Garamond", Georgia, serif`;
    for (const l of sayLines) { g.fillText(l, cx, y); y += story ? 76 : 62; }
    // The lines, on a quiet panel.
    y += 10;
    const px = 110, pw = W - 220, rowH = (it) => (it[3] ? lineH * 1.6 : lineH), ph = list.reduce((a, it) => a + rowH(it), 0) + 30;
    g.save(); g.shadowBlur = 0;
    g.fillStyle = "rgba(8,11,29,.62)"; g.strokeStyle = "rgba(150,170,255,.3)"; g.lineWidth = 2;
    g.beginPath(); g.roundRect(px, y, pw, ph, 28); g.fill(); g.stroke(); g.restore();
    g.textAlign = "left";
    let ly = y + 15 + lineH * 0.68;
    const tx = Math.round(110 * k);
    for (const [icon, text, hi, sub] of list) {
      g.font = `${Math.round((story ? 46 : 40) * k)}px "Segoe UI Emoji", "Segoe UI", sans-serif`; g.fillStyle = "#eef1ff"; g.fillText(icon, px + 34, ly);
      // Too long: smaller, then (only if still too long) shortened.
      let size = Math.round((story ? 44 : 38) * k);
      g.font = `${hi ? 700 : 600} ${size}px Inter, "Segoe UI", sans-serif`;
      while (g.measureText(text).width > pw - tx - 30 && size > 36) { size -= 2; g.font = `${hi ? 700 : 600} ${size}px Inter, "Segoe UI", sans-serif`; }
      g.fillStyle = hi ? "#f0c869" : "#eef1ff";
      let s = text; while (g.measureText(s).width > pw - tx - 30 && s.length > 4) s = s.slice(0, -2);
      g.fillText(s === text ? s : s + "…", px + tx, ly);
      if (sub) {
        g.font = `600 ${Math.round((story ? 36 : 31) * k)}px Inter, "Segoe UI", sans-serif`; g.fillStyle = "#c9cff5";
        g.fillText(sub, px + tx, ly + lineH * 0.62);
      }
      ly += sub ? lineH * 1.6 : lineH;
    }
    // loyd.gg, quietly.
    g.textAlign = "center";
    const fy = H - (story ? 110 : 80);
    g.font = `700 ${story ? 72 : 60}px "Cormorant Garamond", Georgia, serif`;
    const w1 = g.measureText("loyd").width, w2 = g.measureText(".gg").width;
    g.textAlign = "left"; g.fillStyle = "#eef1ff"; g.fillText("loyd", cx - (w1 + w2) / 2, fy); g.fillStyle = "#5ee7ff"; g.fillText(".gg", cx - (w1 + w2) / 2 + w1, fy);
    g.textAlign = "center"; g.fillStyle = "#8d96c4"; g.font = `500 ${story ? 30 : 26}px Inter, "Segoe UI", sans-serif`; g.fillText(t.app, cx, fy + (story ? 48 : 40));
    return c;
  }

  return { draw, lines, saying, RT };
})();
