// loyd.gg Overlay — Settings → Keybinds → "Path of Exile 2": the PoE2
// module's keys (src-tauri/src/loyd/poe2/keys.rs). Click, then press any key,
// combination or mouse side button; Esc cancels, × clears. A key the game,
// Steam or OBS may use gets a short note, never a refusal. Saved in the app's
// settings; the module takes it within seconds.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
(function loydPoe2Keys() {
  // [action, default, label key, label]
  const ACTIONS = [
    ["window", "F7", "loyd.poe2Keys.window", "Overlay on / off"],
    ["startPause", "", "loyd.poe2Keys.startPause", "Start / pause"],
    ["split", "", "loyd.poe2Keys.split", "Act done (split)"],
    ["reset", "", "loyd.poe2Keys.reset", "Reset (press twice)"],
    ["glossary", "", "loyd.poe2Keys.glossary", "Term search"],
    ["itemCheck", "Mouse4", "loyd.poe2Keys.itemCheck", "Item check (the item under the mouse)"],
    ["tree", "F6", "loyd.poe2Keys.tree", "Passive tree window on / off"],
    ["priceCheck", "Ctrl+D", "loyd.poe2Keys.priceCheck", "Check the price (item under the mouse)"],
  ];
  // Keys someone else likely uses: [label, note key, note].
  const TAKEN = [
    ["F1", "loyd.poe2Keys.takenPoe", "PoE2 uses this key"],
    ["F8", "loyd.poe2Keys.takenPoe", "PoE2 uses this key"],
    ["PageUp", "loyd.poe2Keys.takenPoe", "PoE2 uses this key"],
    ["PageDown", "loyd.poe2Keys.takenPoe", "PoE2 uses this key"],
    ["Space", "loyd.poe2Keys.takenPoe", "PoE2 uses this key"],
    ["Tab", "loyd.poe2Keys.takenPoe", "PoE2 uses this key"],
    ["Enter", "loyd.poe2Keys.takenPoe", "PoE2 uses this key"],
    ["F12", "loyd.poe2Keys.takenSteam", "Steam takes screenshots with this key"],
    ["Shift+Tab", "loyd.poe2Keys.takenSteam", "Steam's overlay uses this"],
  ];
  const t = (key, fallback) => window.i18n?.t?.(key, fallback) ?? fallback;
  const keyName = (code) => {
    if (code >= 65 && code <= 90) return String.fromCharCode(code);
    if (code >= 48 && code <= 57) return String(code - 48);
    if (code >= 112 && code <= 123) return `F${code - 111}`;
    if (code >= 96 && code <= 105) return `Num${code - 96}`;
    const names = { 9: "Tab", 13: "Enter", 19: "Pause", 32: "Space", 33: "PageUp", 34: "PageDown", 35: "End", 36: "Home",
      37: "Left", 38: "Up", 39: "Right", 40: "Down", 45: "Insert", 46: "Delete", 145: "ScrollLock" };
    return names[code] || null;
  };
  const note = (label) => {
    if (!label) return "";
    const hit = TAKEN.find(([l]) => l.toLowerCase() === label.toLowerCase());
    if (hit) return t(hit[1], hit[2]);
    if (/^[A-Z0-9]$/.test(label)) return t("loyd.poe2Keys.takenPoe", "PoE2 uses this key");
    if (!label.includes("+") && !label.startsWith("Mouse")) {
      return t("loyd.poe2Keys.single", "Taken for the overlay: the game no longer gets this key");
    }
    return "";
  };
  const get = (action, fallback) => {
    const v = window.javaBridge?.getSetting?.(`loyd.poe2.key.${action}`);
    return v == null ? fallback : v;
  };
  const save = (action, label) => window.javaBridge?.setSetting?.(`loyd.poe2.key.${action}`, label);

  const build = () => {
    const box = document.querySelector(".loydPoe2Keybinds");
    if (!box || box.dataset.built) return;
    box.dataset.built = "1";
    let recording = null;
    // 2.1.50 (NACHTEST 3b): the rows are built before the language is loaded – "No key (button in the
    // overlay)" stayed English. Each row is shown again when the language arrives or changes.
    const again = [];
    window.i18n?.onChange?.(() => again.forEach((f) => f()));
    for (const [action, fallback, labelKey, labelFallback] of ACTIONS) {
      const row = document.createElement("div");
      row.className = "settingsRow settingsRowKeybind";
      const info = document.createElement("div");
      info.className = "settingsInfo";
      const label = document.createElement("div");
      label.className = "settingsLabel";
      label.dataset.i18n = labelKey;
      label.textContent = t(labelKey, labelFallback);
      const hint = document.createElement("div");
      hint.className = "settingsHint loydKeyHint";
      info.append(label, hint);
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "keybindBtn";
      const text = document.createElement("span");
      text.className = "keybindText";
      btn.append(text);
      const clear = document.createElement("button");
      clear.type = "button";
      clear.className = "settingsAction keybindClearBtn";
      clear.textContent = "×";
      clear.title = t("loyd.poe2Keys.clear", "No key");
      const show = (value) => {
        text.textContent = value || t("loyd.poe2Keys.none", "No key (button in the overlay)");
        btn.classList.toggle("isUnset", !value);
        // 2.1.48b: Exiled Exchange 2 uses Ctrl+D too – said, so there is no silent clash.
        hint.textContent = note(value) || (action === "priceCheck" && value ? t("loyd.poe2Keys.ee2", "Also using Exiled Exchange 2? Then change one of the two keys.") : "");
        clear.hidden = !value;
      };
      show(get(action, fallback));
      again.push(() => { if (!btn.classList.contains("isRecording")) show(get(action, fallback)); });
      const done = (value) => {
        document.removeEventListener("keydown", onKey, true);
        document.removeEventListener("mousedown", onMouse, true);
        btn.classList.remove("isRecording");
        recording = null;
        if (value != null) save(action, value);
        show(value != null ? value : get(action, fallback));
      };
      const onKey = (event) => {
        event.preventDefault();
        event.stopPropagation();
        if (event.key === "Escape") return done(null);
        if ([16, 17, 18, 91, 92].includes(event.keyCode)) return;
        const name = keyName(event.keyCode);
        if (!name) return;
        const mods = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift"].filter(Boolean);
        done([...mods, name].join("+"));
      };
      const onMouse = (event) => {
        if (event.button !== 3 && event.button !== 4) return;
        event.preventDefault();
        event.stopPropagation();
        done(event.button === 3 ? "Mouse4" : "Mouse5");
      };
      btn.addEventListener("click", () => {
        if (recording) recording.cancel();
        text.textContent = t("loyd.poe2Keys.press", "Press a key or a mouse side button…");
        btn.classList.add("isRecording");
        recording = { cancel: () => done(null) };
        document.addEventListener("keydown", onKey, true);
        document.addEventListener("mousedown", onMouse, true);
      });
      clear.addEventListener("click", () => {
        if (recording) recording.cancel();
        save(action, "");
        show("");
      });
      const controls = document.createElement("div");
      controls.className = "pluginKeybindControls";
      controls.append(btn, clear);
      row.append(info, controls);
      box.append(row);
    }
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", build);
  else build();
})();
