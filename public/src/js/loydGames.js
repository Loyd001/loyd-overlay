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
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", build);
  else build();
})();
