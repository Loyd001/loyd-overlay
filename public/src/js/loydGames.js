// loyd.gg Overlay — Settings → Connection → "Games": hide a game you don't
// play (no tile on the start page, its overlay never shows; loyd/games.rs
// reads `loyd.games.<id>.hidden` within seconds).
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
(function loydGames() {
  // [id, name]; a new game: a line here and in loyd/games.rs.
  const GAMES = [
    ["aion2", "AION 2"],
    ["poe2", "Path of Exile 2"],
  ];
  const t = (key, fallback) => window.i18n?.t?.(key, fallback) ?? fallback;
  const build = () => {
    const box = document.querySelector(".loydGames");
    if (!box || box.dataset.built) return;
    box.dataset.built = "1";
    for (const [id, name] of GAMES) {
      const row = document.createElement("label");
      row.className = "settingsToggle";
      const label = document.createElement("span");
      label.className = "settingsToggleLabel settingsLabel";
      label.textContent = name;
      label.title = t("loyd.games.tip", "Off: no tile on the start page, the overlay never shows for this game.");
      const control = document.createElement("span");
      control.className = "settingsToggleControl";
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = window.javaBridge?.getSetting?.(`loyd.games.${id}.hidden`) !== "true";
      input.addEventListener("change", () => {
        window.javaBridge?.setSetting?.(`loyd.games.${id}.hidden`, input.checked ? "false" : "true");
      });
      const track = document.createElement("span");
      track.className = "settingsToggleTrack";
      track.setAttribute("aria-hidden", "true");
      control.append(input, track);
      row.append(label, control);
      box.append(row);
    }
  };
  // Path of Exile 2 options: [setting, default on, label key, label].
  const POE2_OPTIONS = [
    ["loyd.poe2.bestTimes", true, "loyd.games.bestTimes", "Path of Exile 2: best times per act (note at the end of an act, comparison on the card)"],
    ["loyd.autoUpdate", true, "loyd.update.auto", "Update automatically (never while a game runs)"],
  ];
  const buildOptions = () => {
    const box = document.querySelector(".loydGames");
    if (!box || box.dataset.optionsBuilt) return;
    box.dataset.optionsBuilt = "1";
    for (const [key, on, labelKey, labelFallback] of POE2_OPTIONS) {
      const row = document.createElement("label");
      row.className = "settingsToggle";
      const label = document.createElement("span");
      label.className = "settingsToggleLabel settingsLabel";
      label.dataset.i18n = labelKey;
      label.textContent = t(labelKey, labelFallback);
      const control = document.createElement("span");
      control.className = "settingsToggleControl";
      const input = document.createElement("input");
      input.type = "checkbox";
      const v = window.javaBridge?.getSetting?.(key);
      input.checked = v == null || v === "" ? on : v === "true";
      input.addEventListener("change", () => window.javaBridge?.setSetting?.(key, input.checked ? "true" : "false"));
      const track = document.createElement("span");
      track.className = "settingsToggleTrack";
      track.setAttribute("aria-hidden", "true");
      control.append(input, track);
      row.append(label, control);
      box.append(row);
    }
  };
  // "Fensterpositionen zurücksetzen": the PoE2 card, the start page and the
  // meter go back to where they start (loyd/poe2/mod.rs, RESET_KEY).
  const buildReset = () => {
    const box = document.querySelector(".loydGames");
    if (!box || box.dataset.resetBuilt) return;
    box.dataset.resetBuilt = "1";
    const row = document.createElement("div");
    row.className = "settingsRow";
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "settingsAction";
    btn.dataset.i18n = "loyd.games.resetPositions";
    btn.textContent = t("loyd.games.resetPositions", "Reset window positions");
    btn.addEventListener("click", () => {
      window.javaBridge?.setSetting?.("loyd.resetPositions", String(Date.now()));
      btn.textContent = t("loyd.games.resetDone", "Reset");
      setTimeout(() => { btn.textContent = t("loyd.games.resetPositions", "Reset window positions"); }, 2500);
    });
    row.append(btn);
    box.append(row);
  };
  // "Jetzt nach Updates suchen" and what the last check came to
  // (loyd/update.rs: loyd.updateCheckNow, loyd.updateStatus).
  const buildUpdate = () => {
    const box = document.querySelector(".loydGames");
    if (!box || box.dataset.updateBuilt) return;
    box.dataset.updateBuilt = "1";
    const row = document.createElement("div");
    row.className = "settingsRow";
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "settingsAction";
    btn.textContent = t("loyd.update.checkNow", "Check for updates now");
    const note = document.createElement("span");
    note.className = "settingsHint";
    note.style.marginLeft = "10px";
    const show = () => {
      const v = String(window.javaBridge?.getSetting?.("loyd.updateStatus") || "");
      const [kind, version] = v.split(":");
      const texts = {
        latest: t("loyd.update.latest", "You have the newest version."),
        offline: t("loyd.update.offline", "No connection to the update server, trying again later."),
        found: t("loyd.update.found", "Update {v} is being downloaded…"),
        waiting: t("loyd.update.waiting", "Update {v} ready, installs once no game runs."),
        installing: t("loyd.update.installing", "Update {v} is being installed…"),
      };
      note.textContent = (texts[kind] || "").replace("{v}", version || "");
    };
    btn.addEventListener("click", () => {
      window.javaBridge?.setSetting?.("loyd.updateStatus", "");
      window.javaBridge?.setSetting?.("loyd.updateCheckNow", String(Date.now()));
      note.textContent = t("loyd.update.checking", "Checking…");
    });
    // The backend writes the status; shown once there is one ("Suche …" until then).
    setInterval(() => { if (window.javaBridge?.getSetting?.("loyd.updateStatus")) show(); }, 2000);
    show();
    row.append(btn, note);
    box.append(row);
  };
  const buildAll = () => { build(); buildOptions(); buildReset(); buildUpdate(); };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", buildAll);
  else buildAll();
})();
