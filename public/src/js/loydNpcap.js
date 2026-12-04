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
