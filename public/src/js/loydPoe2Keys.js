// loyd.gg Overlay — Settings → Keybinds → "Path of Exile 2": the PoE2
// module's keys (src-tauri/src/loyd/poe2/keys.rs). Click a key, press a
// combination (with Ctrl, Alt or Shift); Esc cancels. Saved in the app's
// settings, which the module reads and registers anew within seconds.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
(function loydPoe2Keys() {
  const ACTIONS = [
    ["startPause", "Ctrl+Shift+F9", "loyd.poe2Keys.startPause", "Start / pause"],
    ["split", "Ctrl+Shift+F10", "loyd.poe2Keys.split", "Act done (split)"],
    ["reset", "Ctrl+Shift+F11", "loyd.poe2Keys.reset", "Reset (press twice)"],
    ["window", "Ctrl+Shift+F12", "loyd.poe2Keys.window", "Window on/off"],
  ];
  const t = (key, fallback) => window.i18n?.t?.(key, fallback) ?? fallback;
  const keyName = (code) => {
    if (code >= 65 && code <= 90) return String.fromCharCode(code);
    if (code >= 48 && code <= 57) return String(code - 48);
    if (code >= 112 && code <= 123) return `F${code - 111}`;
    const names = { 33: "PageUp", 34: "PageDown", 35: "End", 36: "Home", 45: "Insert", 46: "Delete", 19: "Pause" };
    return names[code] || null;
  };
  const get = (action, fallback) => window.javaBridge?.getSetting?.(`loyd.poe2.key.${action}`) || fallback;

  const build = () => {
    const box = document.querySelector(".loydPoe2Keybinds");
    if (!box || box.dataset.built) return;
    box.dataset.built = "1";
    let recording = null;
    const rows = ACTIONS.map(([action, fallback, labelKey, labelFallback]) => {
      const row = document.createElement("div");
      row.className = "settingsRow settingsRowKeybind";
      const info = document.createElement("div");
      info.className = "settingsInfo";
      const label = document.createElement("div");
      label.className = "settingsLabel";
      label.dataset.i18n = labelKey;
      label.textContent = t(labelKey, labelFallback);
      info.append(label);
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "keybindBtn";
      const text = document.createElement("span");
      text.className = "keybindText";
      text.textContent = get(action, fallback);
      btn.append(text);
      btn.addEventListener("click", () => {
        if (recording) recording.cancel();
        text.textContent = t("loyd.poe2Keys.press", "Press keys…");
        btn.classList.add("isRecording");
        const onKey = (event) => {
          event.preventDefault();
          event.stopPropagation();
          if (event.key === "Escape") return done(null);
          if ([16, 17, 18, 91, 92].includes(event.keyCode)) return;
          const name = keyName(event.keyCode);
          const mods = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift"].filter(Boolean);
          if (!name || mods.length === 0) {
            text.textContent = t("loyd.poe2Keys.needMod", "With Ctrl, Alt or Shift");
            return;
          }
          done([...mods, name].join("+"));
        };
        const done = (label) => {
          document.removeEventListener("keydown", onKey, true);
          btn.classList.remove("isRecording");
          recording = null;
          if (label) window.javaBridge?.setSetting?.(`loyd.poe2.key.${action}`, label);
          text.textContent = label || get(action, fallback);
        };
        recording = { cancel: () => done(null) };
        document.addEventListener("keydown", onKey, true);
      });
      row.append(info, btn);
      return row;
    });
    box.append(...rows);
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", build);
  else build();
  window.i18n?.onChange?.(() => {
    for (const el of document.querySelectorAll(".loydPoe2Keybinds [data-i18n]")) {
      el.textContent = t(el.dataset.i18n, el.textContent);
    }
  });
})();
