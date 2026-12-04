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
  const buildAll = () => { build(); buildOptions(); buildReset(); };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", buildAll);
  else buildAll();
})();
