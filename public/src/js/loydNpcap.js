// loyd.gg Overlay — Npcap missing: help in the AION meter (only there; PoE2
// needs no Npcap). loyd/npcap.rs repeats "npcap-missing" every few seconds
// and starts the capture once Npcap is installed ("npcap-installed"); no
// restart. Npcap may not be bundled (free licence), so: a link to npcap.com
// and three steps.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
(function loydNpcap() {
  const URL = "https://npcap.com/#download";
  const t = (key, fallback) => window.i18n?.t?.(key, fallback) ?? fallback;
  let box = null, doneTimer = null;
  const render = () => {
    box.innerHTML = "";
    const h = document.createElement("div");
    h.style.cssText = "font-weight:700;font-size:13px;margin-bottom:6px;";
    h.textContent = t("loyd.npcap.title", "For the AION meter you need Npcap once (free).");
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = t("loyd.npcap.download", "Download Npcap");
    btn.style.cssText = "margin:2px 0 8px;padding:5px 12px;border-radius:6px;border:0;font-weight:700;cursor:pointer;background:linear-gradient(90deg,#6f5ae0,#5546c4);color:#fff;";
    btn.addEventListener("click", () => window.javaBridge?.openBrowser?.(URL));
    const ol = document.createElement("ol");
    ol.style.cssText = "margin:0;padding-left:18px;font-size:12px;line-height:1.45;";
    for (const [k, f] of [
      ["loyd.npcap.step1", "Open the downloaded installer and click \"I Agree\"."],
      ["loyd.npcap.step2", "Tick \"Install Npcap in WinPcap API-compatible Mode\", leave the rest as it is, click \"Install\"."],
      ["loyd.npcap.step3", "Click \"Finish\". The meter notices Npcap by itself, no restart needed."],
    ]) {
      const li = document.createElement("li");
      li.textContent = t(k, f);
      ol.append(li);
    }
    box.append(h, btn, ol);
  };
  const ensure = () => {
    if (box) return box;
    const meter = document.querySelector(".meter");
    if (!meter) return null;
    box = document.createElement("div");
    box.className = "loydNpcap";
    box.style.cssText = "margin:8px 10px;padding:10px 12px;border-radius:10px;background:rgba(26,31,74,.92);border:1px solid #5ee7ff;color:#eef1ff;";
    meter.prepend(box);
    return box;
  };
  // 2.1.50 (NACHTEST 3b): drawn again when the language arrives or changes – never left in English.
  window.i18n?.onChange?.(() => { if (box && !box.hidden && box.querySelector("ol")) render(); });
  window.loydNpcap = {
    missing() {
      if (!ensure()) return;
      clearTimeout(doneTimer);
      render();
      box.hidden = false;
    },
    installed() {
      if (!ensure()) return;
      box.textContent = t("loyd.npcap.found", "Npcap found – the meter is running.");
      box.hidden = false;
      doneTimer = setTimeout(() => { box.hidden = true; }, 6000);
    },
  };
})();

// ✨ in the meter's header: "Was kann die App?" while playing (games.rs
// watches loyd.openFeatures).
(function loydFeaturesButton() {
  const t = (key, fallback) => window.i18n?.t?.(key, fallback) ?? fallback;
  const add = () => {
    const btns = document.querySelector(".meter .headerBtns");
    if (!btns || btns.querySelector(".loydFeatBtn")) return;
    const b = document.createElement("div");
    b.className = "headerBtn loydFeatBtn";
    b.setAttribute("role", "button");
    b.tabIndex = 0;
    b.dataset.i18n = "loyd.featuresBtn";
    b.textContent = t("loyd.featuresBtn", "✨ Features");
    b.dataset.i18nTitle = "loyd.features";
    b.style.cssText = "width:auto;padding:0 7px;font-size:11.5px;font-weight:600;line-height:1;display:grid;place-items:center;white-space:nowrap;border-radius:6px;border:1px solid rgba(94,231,255,.55);";
    b.title = t("loyd.features", "What can the app do?");
    b.addEventListener("click", (e) => { e.stopPropagation(); window.javaBridge?.setSetting?.("loyd.openFeatures", String(Date.now())); });
    btns.insertBefore(b, btns.querySelector(".settingsBtn"));
  };
  setInterval(add, 2000);
  add();
})();

// An update downloaded and waiting while AION runs (loyd/update.rs:
// loyd.updateStatus "waiting:<v>"): a note with "Jetzt installieren"; a
// second click installs (the overlay restarts, the game runs on).
(function loydUpdateReady() {
  const t = (key, fallback) => window.i18n?.t?.(key, fallback) ?? fallback;
  let box = null, armed = false;
  setInterval(() => {
    const v = String(window.javaBridge?.getSetting?.("loyd.updateStatus") || "");
    const meter = document.querySelector(".meter");
    if (!meter) return;
    if (!/^(waiting|ready):/.test(v)) { if (box) box.hidden = true; armed = false; return; }
    if (!box) {
      box = document.createElement("div");
      box.className = "loydUpdateReady";
      box.style.cssText = "margin:6px 10px;padding:6px 9px;border-radius:8px;border:1px solid #5ee7ff;background:rgba(26,31,74,.92);color:#eef1ff;font-size:12px;display:flex;gap:8px;align-items:center;";
      const text = document.createElement("span");
      text.style.flex = "1";
      const btn = document.createElement("button");
      btn.type = "button";
      btn.style.cssText = "border:0;border-radius:6px;padding:3px 9px;font-weight:700;cursor:pointer;background:#5ee7ff;color:#080b1d;";
      btn.addEventListener("click", () => {
        if (!armed) { armed = true; return; }
        window.javaBridge?.setSetting?.("loyd.updateInstallNow", String(Date.now()));
      });
      box.append(text, btn);
      meter.prepend(box);
    }
    box.hidden = false;
    box.firstChild.textContent = t("loyd.update.ready", "Update {v} ready – installs after you play.").replace("{v}", v.split(":")[1] || "");
    box.lastChild.textContent = armed ? t("loyd.update.installSure", "Overlay restarts (game keeps running) – click again") : t("loyd.update.installNow", "Install now");
  }, 1000);
})();
