// loyd.gg Overlay — additions to the meter window, drawn after A2Tools draws
// its rows (DpsApp.updateMeterTotalBar), so A2Tools' files stay as they are:
//
// - summary under the title: the group's DPS large, the fight time, the
//   group's deaths, and the attempt at this boss ("Versuch 3")
// - column heads over the rows, following the metrics shown
// - current DPS per player (the last 8 s), beside the average
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
(function loydMeter() {
  const NOW_WINDOW_MS = 8000;
  const ATTEMPTS_KEY = "loyd.attempts";
  const t = (key, fallback) => window.i18n?.t?.(key, fallback) ?? fallback;

  // Per row id: [time ms, total damage] samples, newest last.
  const samples = new Map();
  let lastBattleMs = null;
  let lastBoss = "";

  const attempts = () => {
    try {
      const v = JSON.parse(localStorage.getItem(ATTEMPTS_KEY) || "{}");
      return v.day === new Date().toDateString() ? v : { day: new Date().toDateString(), bosses: {} };
    } catch {
      return { day: new Date().toDateString(), bosses: {} };
    }
  };

  // A new pull of the same boss: the fight time starts again under its name.
  const noteAttempt = (boss, battleMs) => {
    if (!boss) {
      lastBoss = "";
      lastBattleMs = null;
      return 0;
    }
    const a = attempts();
    const entered = boss !== lastBoss;
    const restarted = !entered && lastBattleMs != null && battleMs + 5000 < lastBattleMs;
    if ((entered || restarted) && battleMs > 0) {
      a.bosses[boss] = (a.bosses[boss] || 0) + 1;
      try { localStorage.setItem(ATTEMPTS_KEY, JSON.stringify(a)); } catch { /* full */ }
    }
    if (battleMs > 0) {
      lastBoss = boss;
      lastBattleMs = battleMs;
    }
    return a.bosses[boss] || 0;
  };

  const ensure = () => {
    const meter = document.querySelector(".meter");
    const header = meter?.querySelector(".header");
    const list = document.querySelector(".list:not(.barPreviewList)");
    if (!meter || !header || !list) return null;
    let summary = meter.querySelector(".loydSummary");
    if (!summary) {
      summary = document.createElement("div");
      summary.className = "loydSummary";
      summary.innerHTML =
        '<span class="loydTotalDps"></span><span class="loydTime"></span>' +
        '<span class="loydDeaths"></span><span class="loydTry"></span>';
      header.after(summary);
    }
    let heads = meter.querySelector(".loydColHeads");
    if (!heads) {
      heads = document.createElement("div");
      heads.className = "loydColHeads";
      list.before(heads);
    }
    return { summary, heads, list };
  };

  const render = (app, rows) => {
    if (window.__A2_VIEW__ && window.__A2_VIEW__ !== "main") return;
    const els = ensure();
    if (!els) return;
    const shown = (Array.isArray(rows) ? rows : []).filter((r) => !r?.isOthers);
    const any = shown.length > 0;
    els.summary.hidden = !any;
    els.heads.hidden = !any;
    if (!any) {
      samples.clear();
      return;
    }

    // Summary.
    const totalDps = shown.reduce((s, r) => s + (Number(r.dps) || 0), 0);
    const deaths = shown.reduce((s, r) => s + (Number(r.deaths) || 0), 0);
    const battleMs = Number(app._lastBattleTimeMs) || 0;
    const fmt = (n) => (app.formatDpsThousands ? app.formatDpsThousands(n) : String(Math.round(n)));
    els.summary.querySelector(".loydTotalDps").innerHTML =
      `${fmt(totalDps)}<small>${shown.length > 1 ? t("loyd.meter.groupDps", "DPS Gruppe") : t("loyd.meter.ownDps", "Dein DPS")}</small>`;
    const tick = document.querySelector(".battleTime .tick")?.textContent || "";
    els.summary.querySelector(".loydTime").textContent = tick;
    const deathEl = els.summary.querySelector(".loydDeaths");
    deathEl.textContent = deaths > 0 ? `☠ ${deaths}` : "";
    const isBoss = app.lastTargetMode === "bossTargets" || Number(app.lastDungeonId) > 0;
    const boss = isBoss ? String(app.lastTargetName || "").trim() : "";
    const n = noteAttempt(boss, battleMs);
    els.summary.querySelector(".loydTry").textContent =
      boss && n > 0 ? `${t("loyd.meter.attempt", "Versuch")} ${n}` : "";

    // Column heads, as wide as the columns under them.
    const metrics = [app.displayMode || "dps", ...(app.extraMetrics || [])];
    const label = (m) => {
      // Written out: the short "SCH" was not understood (TEST-2d).
      if (m === "totalDamage") return t("loyd.meter.damage", "Schaden");
      const l = app.metricLabels?.(m);
      return l ? t(l[0], l[1]) : m;
    };
    const cols = [`<span class="loydColNow" title="${t("loyd.meter.nowTip", "DPS der letzten 8 Sekunden")}">${t("loyd.meter.now", "JETZT")}</span>`]
      .concat(metrics.map((m) => `<span class="loydCol" style="min-width:var(--mw-${m},0)"><small>${label(m)}</small></span>`))
      .concat(`<span class="loydColShare">%</span>`);
    const html =
      `<span class="loydColRank"></span><span class="loydColIcon"></span>` +
      `<span class="loydColName">${t("loyd.meter.player", "Spieler")}</span>` +
      `<span class="loydColNums">${cols.join("")}</span>`;
    if (els.heads.innerHTML !== html) els.heads.innerHTML = html;
    for (const m of metrics) {
      const w = els.list.style.getPropertyValue(`--mw-${m}`);
      if (w) els.heads.style.setProperty(`--mw-${m}`, w);
    }

    // Current DPS per row: damage over the last 8 s of samples.
    const now = performance.now();
    for (const r of shown) {
      const id = String(r.id);
      const total = Number(r.totalDamage) || 0;
      const list = samples.get(id) || [];
      if (!list.length || list[list.length - 1][1] !== total || now - list[list.length - 1][0] > 500) list.push([now, total]);
      while (list.length > 2 && now - list[0][0] > NOW_WINDOW_MS) list.shift();
      samples.set(id, list);
      const [t0, d0] = list[0];
      const span = (now - t0) / 1000;
      const current = span >= 2 ? (total - d0) / span : null;
      const row = els.list.querySelector(`.item[data-row-id="${CSS.escape(id)}"] .dps`);
      if (!row) continue;
      let el = row.querySelector(".loydNow");
      if (!el) {
        el = document.createElement("p");
        el.className = "loydNow";
        row.prepend(el);
      }
      el.textContent = current == null ? "–" : fmt(Math.max(0, current));
    }
  };

  const hook = () => {
    if (typeof DpsApp === "undefined" || !DpsApp.prototype?.updateMeterTotalBar) {
      setTimeout(hook, 200);
      return;
    }
    if (DpsApp.prototype.__loydHooked) return;
    const original = DpsApp.prototype.updateMeterTotalBar;
    DpsApp.prototype.updateMeterTotalBar = function loydUpdateMeterTotalBar(rows) {
      original.call(this, rows);
      try { render(this, rows); } catch (e) { console.warn("loyd meter", e); }
    };
    DpsApp.prototype.__loydHooked = true;
  };
  hook();

  // 2.1.54 (TEST-54, Loyd): the mode picks itself – a training dummy TRAIN, a boss BOSS, else TARGET
  // (loyd/meter_auto.rs sends "loyd-meter-mode"; off in Settings → Games: the mode by hand as before).
  const follow = () => {
    const listen = window.__TAURI__?.event?.listen;
    if (!listen || window.A2_VIEW === "details" || window.A2_VIEW === "history" || window.A2_VIEW === "settings") return;
    listen("loyd-meter-mode", (event) => {
      const mode = event?.payload?.mode;
      const app = typeof DpsApp !== "undefined" ? DpsApp.instance : null;
      if (!app || !mode || app.targetSelection === mode) return;
      app.setTargetSelection(mode, { persist: false, syncBackend: true, reason: "loyd auto" });
      try { if (!app.isCollapse) app.fetchDps(); } catch {}
    });
  };
  follow();
})();
