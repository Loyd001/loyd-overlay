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
    ["loyd.poe2.callouts", true, "loyd.games.callouts", "Path of Exile 2: dodge notes (when a boss announces an attack)"],
    ["loyd.poe2.itemCheck", true, "loyd.games.itemCheck", "Path of Exile 2: item check (mouse side button or Ctrl+C over an item: what it does and whether it is worth keeping)"],
    ["loyd.poe2.craft", true, "loyd.games.craft", "Path of Exile 2: crafting tips in the item check (which orb does what to the item)"],
    ["loyd.poe2.build", true, "loyd.games.build", "Path of Exile 2: build companion (next passive point and gems at every level up)"],
    ["loyd.poe2.price", true, "loyd.games.price", "Path of Exile 2: price check (with the item check, a price from GGG's official trade site)"],
    ["loyd.poe2.missWarn", true, "loyd.games.missWarn", "Path of Exile 2: “Miss nothing” at the end of an act (★ rewards left behind)"],
    ["loyd.poe2.levelWarn", true, "loyd.games.levelWarn", "Path of Exile 2: a note when you're well below the area level"],
    ["loyd.poe2.hintTrial", true, "loyd.games.hintTrial", "Path of Exile 2: reminder of the Ascendancy trial (shortly before)"],
    ["loyd.poe2.hintBoots", true, "loyd.games.hintBoots", "Path of Exile 2: reminder of boots with movement speed (each new act)"],
    ["loyd.poe2.hintLeague", true, "loyd.games.hintLeague", "Path of Exile 2: league note in act 1 (Varric, Conquerors of Wraeclast)"],
    ["loyd.poe2.hintGold", true, "loyd.games.hintGold", "Path of Exile 2: “pick up gold” note in act 1"],
    ["loyd.poe2.loydRace", true, "loyd.games.loydRace", "Path of Exile 2: show the comparison with Loyd (race against Loyd)"],
    ["loyd.poe2.onlyInFront", true, "loyd.games.onlyInFront", "Path of Exile 2: only show the card while PoE2 is in front"],
    ["loyd.poe2.tips", true, "loyd.games.tips", "Path of Exile 2: tips at the bottom of the card (only in town)"],
    ["loyd.poe2.guideBtn", true, "loyd.games.guideBtn", "Path of Exile 2: “❓ Guide” button on the card"],
    ["loyd.poe2.trade", true, "loyd.games.trade", "Path of Exile 2: buy requests (a buyer's whisper as a small card with copy buttons)"],
    ["loyd.poe2.tradeSound", true, "loyd.games.tradeSound", "Path of Exile 2: sound for a buy request"],
    ["loyd.poe2.filterSounds", true, "loyd.games.filterSounds", "Path of Exile 2: loot filter sounds (own loyd.gg sounds)"],
    ["loyd.poe2.streamerMode", false, "loyd.games.streamerMode", "Streamer mode (only for Loyd: race times to loyd.gg)"],
    ["loyd.live", true, "loyd.games.live", "Note when Loyd is live on Twitch (card and start page)"],
    // 2.1.50: Asleyia live – a small line in the build box (never the big note).
    ["loyd.liveAsleyia", true, "loyd.games.liveAsleyia", "Line when Asleyia is live on Twitch (build box)"],
    // 2.1.47: the anonymous sign of life for loyd.gg (heartbeat.rs).
    ["loyd.heartbeat", true, "loyd.games.heartbeat", "Anonymous sign of life to loyd.gg (version and game only, every 5 minutes – for the “X are playing” count)"],

    ["loyd.autoUpdate", true, "loyd.update.auto", "Update automatically (a note on the card, one click to install – otherwise when you close the game)"],
    ["loyd.sound", true, "loyd.sound.on", "Sounds (level up, dodge notes, milestones, update ready)"],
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
      // 2.1.50: Asleyia's line follows Loyd's live note until set by hand (live.rs asleyia_on).
      if (key === "loyd.liveAsleyia" && (v == null || v === "")) input.checked = window.javaBridge?.getSetting?.("loyd.live") !== "false" && window.javaBridge?.getSetting?.("loyd.poe2.liveNote") !== "aus";
      input.addEventListener("change", () => window.javaBridge?.setSetting?.(key, input.checked ? "true" : "false"));
      const track = document.createElement("span");
      track.className = "settingsToggleTrack";
      track.setAttribute("aria-hidden", "true");
      control.append(input, track);
      row.append(label, control);
      box.append(row);
    }
  };
  // 2.1.54 (TEST-54, Loyd): the AION 2 meter by itself – mode and the pause until a new fight
  // (loyd/meter_auto.rs reads both every second).
  const buildMeter = () => {
    const box = document.querySelector(".loydGames");
    if (!box || box.dataset.meterBuilt) return;
    box.dataset.meterBuilt = "1";
    const row = document.createElement("label");
    row.className = "settingsToggle";
    const label = document.createElement("span");
    label.className = "settingsToggleLabel settingsLabel";
    label.dataset.i18n = "loyd.games.meterAuto";
    label.textContent = t("loyd.games.meterAuto", "AION 2: the meter picks its mode itself");
    const control = document.createElement("span");
    control.className = "settingsToggleControl";
    const input = document.createElement("input");
    input.type = "checkbox";
    input.checked = window.javaBridge?.getSetting?.("loyd.meter.autoMode") !== "false";
    input.addEventListener("change", () => window.javaBridge?.setSetting?.("loyd.meter.autoMode", input.checked ? "true" : "false"));
    const track = document.createElement("span");
    track.className = "settingsToggleTrack";
    track.setAttribute("aria-hidden", "true");
    control.append(input, track);
    row.append(label, control);
    box.append(row);
    const prow = document.createElement("div");
    prow.className = "settingsRow loydRow";
    const plabel = document.createElement("span");
    plabel.className = "settingsLabel";
    plabel.dataset.i18n = "loyd.games.meterPause";
    plabel.textContent = t("loyd.games.meterPause", "AION 2: a new fight after this many seconds without damage");
    const sel = document.createElement("select");
    const now = window.javaBridge?.getSetting?.("loyd.meter.newFightS") || "10";
    for (const s of [5, 10, 15, 20, 30, 45, 60]) {
      const o = document.createElement("option");
      o.value = String(s);
      o.textContent = t("loyd.games.meterPauseS", "{n} s").replace("{n}", s);
      if (String(s) === now) o.selected = true;
      sel.append(o);
    }
    sel.addEventListener("change", () => window.javaBridge?.setSetting?.("loyd.meter.newFightS", sel.value));
    prow.append(plabel, sel);
    box.append(prow);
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
    // "Gesammelte Gebiete öffnen": the launch-day area file for loyd.gg
    // (Documents\loyd.gg\gebiete-gesammelt.json), shown in Explorer.
    const areas = document.createElement("button");
    areas.type = "button";
    areas.className = "settingsAction";
    areas.dataset.i18n = "loyd.games.openAreas";
    areas.textContent = t("loyd.games.openAreas", "Open collected areas");
    areas.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.poe2.openAreas", String(Date.now())));
    // "Einführung erneut zeigen": the introduction of the game shown (guide.rs).
    const intro = document.createElement("button");
    intro.type = "button";
    intro.className = "settingsAction";
    intro.dataset.i18n = "loyd.games.introAgain";
    intro.textContent = t("loyd.games.introAgain", "Show the introduction again");
    intro.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.introAgain", String(Date.now())));
    row.append(btn, areas, intro);
    box.append(row);
  };
  // "Jetzt nach Updates suchen" and what the check came to, shown at once
  // ("Suche nach Updates …") and as the backend answers (loyd/update.rs
  // writes loyd.updateStatus: latest:<v>, found:<v>, waiting:<v>,
  // installing:<v>, offline). Texts looked up when shown, so they follow
  // the language (TEST-5: English, and nothing visible).
  const statusText = (value) => {
    const [kind, version = ""] = String(value || "").split(":");
    const keys = {
      checking: ["loyd.update.checking", "Checking for updates…"],
      latest: ["loyd.update.latest", "You have the newest version ({v})."],
      found: ["loyd.update.found", "Update {v} found – downloading…"],
      waiting: ["loyd.update.waiting", "Update {v} found – installs once no game runs."],
      installing: ["loyd.update.installing", "Update {v} is being installed…"],
      offline: ["loyd.update.offline", "Update server not reachable, trying again later."],
      ready: ["loyd.update.alreadyReady", "Update {v} is already ready – installs after you play, or install it now."],
      busy: ["loyd.update.busy", "Already looking for updates…"],
      noAnswer: ["loyd.update.noAnswer", "No answer from the update check – try again later."],
    };
    const k = keys[kind];
    return k ? t(k[0], k[1]).replace("{v}", version) : "";
  };
  const buildUpdate = () => {
    const box = document.querySelector(".loydGames");
    if (!box || box.dataset.updateBuilt) return;
    box.dataset.updateBuilt = "1";
    // 2.1.34: the Microsoft Store package updates through the Store.
    if (window.javaBridge?.getSetting?.("loyd.storeBuild") === "true") {
      const p = document.createElement("p");
      p.className = "settingsHint";
      p.dataset.i18n = "loyd.update.store";
      p.textContent = t("loyd.update.store", "Updates come through the Microsoft Store.");
      box.append(p);
      return;
    }
    const row = document.createElement("div");
    row.className = "settingsRow";
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "settingsAction";
    btn.dataset.i18n = "loyd.update.checkNow";
    btn.textContent = t("loyd.update.checkNow", "Check for updates now");
    row.append(btn);
    const status = document.createElement("div");
    status.className = "loydUpdateStatus";
    status.style.cssText = "display:block;margin:4px 0 10px;font-size:12.5px;color:var(--accent,#5ee7ff);min-height:16px;";
    let shown = null, waiting = false, askedAt = 0;
    const show = (value) => { shown = value; status.textContent = statusText(value); install.style.display = /^(waiting|ready):/.test(String(value || "")) ? "" : "none"; };
    // "Jetzt installieren" when one waits (the overlay restarts, a game runs on).
    const install = document.createElement("button");
    install.type = "button";
    install.className = "settingsAction";
    install.style.display = "none";
    install.dataset.i18n = "loyd.update.installNow";
    install.textContent = t("loyd.update.installNow", "Install now");
    install.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.updateInstallNow", String(Date.now())));
    row.append(install);
    btn.addEventListener("click", () => {
      // One waiting or a search running: say so at once, no new search.
      if (/^(waiting|ready):/.test(String(shown || ""))) { show("ready:" + String(shown).split(":")[1]); return; }
      if (waiting) { show("busy"); return; }
      waiting = true;
      askedAt = Date.now();
      show("checking");
      window.javaBridge?.setSetting?.("loyd.updateStatus", "");
      window.javaBridge?.setSetting?.("loyd.updateCheckNow", String(Date.now()));
    });
    setInterval(() => {
      const v = window.javaBridge?.getSetting?.("loyd.updateStatus") || "";
      if (v && v !== shown) { waiting = false; show(v); }
      else if (waiting && Date.now() - askedAt > 45000) { waiting = false; show("noAnswer"); }
      else if (!v && !waiting && shown !== null) show(null);
      // Texts loaded or the language changed meanwhile: in the right language.
      else if (shown !== null && status.textContent !== statusText(shown)) show(shown);
    }, 700);
    const v0 = window.javaBridge?.getSetting?.("loyd.updateStatus");
    if (v0) show(v0);
    box.append(row, status);
  };
  // Sound volume and "Ton testen" (the tones are made here, no files).
  const buildSound = () => {
    const box = document.querySelector(".loydGames");
    if (!box || box.dataset.soundBuilt) return;
    box.dataset.soundBuilt = "1";
    const row = document.createElement("div");
    row.className = "settingsRow loydRow";
    const label = document.createElement("span");
    label.className = "settingsLabel";
    label.dataset.i18n = "loyd.sound.volume";
    label.textContent = t("loyd.sound.volume", "Volume");
    const range = document.createElement("input");
    range.type = "range"; range.min = "0"; range.max = "100";
    range.value = window.javaBridge?.getSetting?.("loyd.soundVolume") || "35";
    range.style.cssText = "flex:1;min-width:120px;max-width:220px;";
    range.addEventListener("change", () => window.javaBridge?.setSetting?.("loyd.soundVolume", range.value));
    const test = document.createElement("button");
    test.type = "button"; test.className = "settingsAction";
    test.dataset.i18n = "loyd.sound.test";
    test.textContent = t("loyd.sound.test", "Test sound");
    test.addEventListener("click", () => {
      try {
        const ac = new AudioContext();
        [660, 880].forEach((f, i) => {
          const o = ac.createOscillator(), g = ac.createGain(), t0 = ac.currentTime + i * 0.13;
          o.frequency.value = f; g.gain.setValueAtTime(0, t0); g.gain.linearRampToValueAtTime(0.25 * range.value / 100, t0 + 0.02); g.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.12);
          o.connect(g).connect(ac.destination); o.start(t0); o.stop(t0 + 0.14);
        });
      } catch {}
    });
    row.append(label, range, test);
    box.append(row);
  };
  // "Karte anpassen" (its own window), the price check's league, and the
  // streamer key (Loyd's app only: sends his act times; never shown again
  // in full, never in a log).
  const buildPoe2More = () => {
    const box = document.querySelector(".loydGames");
    if (!box || box.dataset.poe2MoreBuilt) return;
    box.dataset.poe2MoreBuilt = "1";
    const row = document.createElement("div");
    row.className = "settingsRow";
    const card = document.createElement("button");
    card.type = "button";
    card.className = "settingsAction";
    card.dataset.i18n = "loyd.games.cardLook";
    card.textContent = t("loyd.games.cardLook", "Customize the card");
    card.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.poe2.cardPanel", String(Date.now())));
    // Kaufanfragen: an example card, no real buyer needed (TEST-18).
    const example = document.createElement("button");
    example.type = "button";
    example.className = "settingsAction";
    example.dataset.i18n = "loyd.games.tradeTest";
    example.textContent = t("loyd.games.tradeTest", "Show an example buy request");
    example.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.poe2.tradeTest", String(Date.now())));
    // 2.1.27: the loot filter (written into DocumentsMy GamesPath of Exile 2,
    // only our own file) and an example of the live note.
    const filter = document.createElement("button");
    filter.type = "button";
    filter.className = "settingsAction";
    filter.dataset.i18n = "loyd.games.filterInstall";
    filter.textContent = t("loyd.games.filterInstall", "Install the leveling filter");
    filter.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.poe2.filterInstall", String(Date.now())));
    const live = document.createElement("button");
    live.type = "button";
    live.className = "settingsAction";
    live.dataset.i18n = "loyd.games.liveTest";
    live.textContent = t("loyd.games.liveTest", "Show the live note (example)");
    live.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.liveTest", String(Date.now())));
    // 2.1.50: an example of Asleyia's line (a minute, in the build box).
    const liveA = document.createElement("button");
    liveA.type = "button";
    liveA.className = "settingsAction";
    liveA.dataset.i18n = "loyd.games.liveAsleyiaTest";
    liveA.textContent = t("loyd.games.liveAsleyiaTest", "Show Asleyia's live line (example)");
    liveA.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.liveAsleyiaTest", String(Date.now())));
    // 2.1.48: an example of the update note over the game (attention.rs).
    const upd = document.createElement("button");
    upd.type = "button";
    upd.className = "settingsAction";
    upd.dataset.i18n = "loyd.games.updateTest";
    upd.textContent = t("loyd.games.updateTest", "Show the update note (example)");
    upd.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.updateTest", String(Date.now())));
    row.append(card, example, filter, live, liveA, upd);
    row.style.cssText = "display:flex;gap:8px;flex-wrap:wrap;";
    box.append(row);
    // The loot filter's step: Sanft / Normal / Streng (filter.rs; the app writes it anew).
    const tierRow = document.createElement("label");
    tierRow.className = "settingsRow loydRow";
    tierRow.style.cssText = "display:flex;gap:10px;align-items:center;flex-wrap:wrap;";
    const tierLabel = document.createElement("span");
    tierLabel.className = "settingsLabel";
    tierLabel.dataset.i18n = "loyd.games.filterTier";
    tierLabel.textContent = t("loyd.games.filterTier", "Loot filter: how strict");
    const tierSel = document.createElement("select");
    for (const [v, k, fb] of [["gentle", "loyd.games.filterGentle", "Gentle – hide nothing"], ["normal", "loyd.games.filterNormal", "Normal – junk that doesn't fit goes"], ["strict", "loyd.games.filterStrict", "Strict – only valuables and what fits"]]) {
      const o = document.createElement("option");
      o.value = v; o.dataset.i18n = k; o.textContent = t(k, fb);
      tierSel.append(o);
    }
    tierSel.value = window.javaBridge?.getSetting?.("loyd.poe2.filterTier") || "normal";
    tierSel.addEventListener("change", () => window.javaBridge?.setSetting?.("loyd.poe2.filterTier", tierSel.value));
    tierRow.append(tierLabel, tierSel);
    box.append(tierRow);
    // 2.1.33: Discord-Status – always while the app is open, only while
    // playing, or off (loyd/discord.rs; the old on/off is read as always/off).
    const dRow = document.createElement("label");
    dRow.className = "settingsRow loydRow";
    dRow.style.cssText = "display:flex;gap:10px;align-items:center;flex-wrap:wrap;";
    const dLabel = document.createElement("span");
    dLabel.className = "settingsLabel";
    dLabel.dataset.i18n = "loyd.games.discord";
    dLabel.textContent = t("loyd.games.discord", "Discord status");
    const dSel = document.createElement("select");
    for (const [v, k, fb] of [["always", "loyd.games.discordAlways", "Always while the app is open"], ["playing", "loyd.games.discordPlaying", "Only while playing PoE2 / Aion 2"], ["off", "loyd.games.discordOff", "Off"]]) {
      const o = document.createElement("option");
      o.value = v; o.dataset.i18n = k; o.textContent = t(k, fb);
      dSel.append(o);
    }
    const dNow = window.javaBridge?.getSetting?.("loyd.discord") || "";
    dSel.value = dNow === "false" || dNow === "off" ? "off" : dNow === "playing" ? "playing" : "always";
    dSel.addEventListener("change", () => window.javaBridge?.setSetting?.("loyd.discord", dSel.value));
    dRow.append(dLabel, dSel);
    // 2.1.37e (Loyd did not find it): its own point at the top of the settings.
    const dHead = document.createElement("div");
    dHead.className = "settingsLabel";
    dHead.style.cssText = "font-weight:700;margin-top:2px;";
    dHead.dataset.i18n = "loyd.games.discordTitle";
    dHead.textContent = t("loyd.games.discordTitle", "Discord status");
    const dHint = document.createElement("div");
    dHint.className = "settingsHint";
    dHint.dataset.i18n = "loyd.games.discordHint";
    dHint.textContent = t("loyd.games.discordHint", "Discord shows the game first, e.g. \"Path of Exile 2 · Act 1 · Clearfell\", with \"with loyd.gg\" small below. Off: no status from the app.");
    const dSep = document.createElement("div");
    dSep.style.cssText = "height:1px;background:rgba(255,255,255,.08);margin:8px 0;";
    box.prepend(dHead, dHint, dRow, dSep);
    const field = (key, labelKey, label, type, phKey, ph) => {
      const r = document.createElement("label");
      r.className = "settingsRow loydRow";
      r.style.cssText = "display:flex;gap:10px;align-items:center;flex-wrap:wrap;";
      const l = document.createElement("span");
      l.className = "settingsLabel";
      l.dataset.i18n = labelKey;
      l.textContent = t(labelKey, label);
      const input = document.createElement("input");
      input.type = type;
      input.autocomplete = "off";
      input.spellcheck = false;
      input.style.cssText = "flex:1;min-width:160px;max-width:260px;";
      if (phKey) { input.placeholder = t(phKey, ph); input.dataset.i18nPlaceholder = phKey; }
      input.value = window.javaBridge?.getSetting?.(key) || "";
      input.addEventListener("change", () => window.javaBridge?.setSetting?.(key, input.value.trim()));
      r.append(l, input);
      box.append(r);
      return r;
    };
    field("loyd.poe2.league", "loyd.games.league", "League for the price check", "text", "loyd.games.leaguePh", "automatic (current league)");
    // Only in streamer mode (TEST-20: every player saw it). Never shown, logged or exported.
    const keyRow = field("loyd.poe2.streamerKey", "loyd.games.streamerKey", "Streamer key (for Loyd only – leave empty)", "password", null, "");
    const hint = document.createElement("div");
    hint.className = "settingsHint";
    hint.dataset.i18n = "loyd.games.streamerKeyHint";
    hint.textContent = t("loyd.games.streamerKeyHint", "With a key, the app sends Loyd's act time to loyd.gg at the end of an act. The key stays on this PC only.");
    hint.style.cssText = "font-size:12px;opacity:.8;margin:2px 0 10px;";
    box.append(hint);
    const streamer = () => {
      const on = window.javaBridge?.getSetting?.("loyd.poe2.streamerMode") === "true";
      keyRow.style.display = on ? "flex" : "none";
      hint.style.display = on ? "" : "none";
    };
    streamer();
    setInterval(streamer, 1000);
  };
  // Settings → Über: when loyd.gg's data last changed and was checked, and a
  // button to check now (src-tauri/src/loyd/poe2/data.rs).
  const buildData = () => {
    const about = document.getElementById("settingsSection-about");
    if (!about || about.dataset.loydData) return;
    about.dataset.loydData = "1";
    const h = document.createElement("h2");
    h.className = "settingsSectionTitle";
    h.dataset.i18n = "loyd.games.dataTitle";
    h.textContent = t("loyd.games.dataTitle", "Data from loyd.gg");
    const line = document.createElement("p");
    line.className = "settingsHint";
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "settingsAction";
    btn.dataset.i18n = "loyd.games.dataCheck";
    btn.textContent = t("loyd.games.dataCheck", "Check data now");
    // Which Client.txt the app reads (2.1.31), always shown (2.1.32, TEST-23:
    // the line was missing) right under "Path of Exile 2"; not found: the
    // folder picker. And "Meine Ausrüstung" (the pieces kept as worn).
    const logLine = document.createElement("p");
    logLine.className = "settingsHint";
    logLine.style.cssText = "word-break:break-all;font-weight:600;";
    const logRow = document.createElement("div");
    logRow.style.cssText = "display:flex;gap:8px;flex-wrap:wrap;margin:4px 0 8px;";
    const pick = document.createElement("button");
    pick.type = "button";
    pick.className = "settingsAction";
    pick.dataset.i18n = "loyd.games.logPick";
    pick.textContent = t("loyd.games.logPick", "📁 Pick the folder");
    pick.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.poe2.pickLogAsk", String(Date.now())));
    const gear = document.createElement("button");
    gear.type = "button";
    gear.className = "settingsAction";
    gear.dataset.i18n = "loyd.games.gear";
    gear.textContent = t("loyd.games.gear", "🎒 My gear");
    gear.addEventListener("click", () => window.javaBridge?.setSetting?.("loyd.poe2.gearOpen", String(Date.now())));
    logRow.append(pick, gear);
    const poe2Text = about.querySelector('[data-i18n="loyd.poe2Text"]');
    if (poe2Text) poe2Text.after(logLine, logRow); else about.append(logLine, logRow);
    // 2.1.34 (TEST-24): asked from the PoE2 module itself – the file its route
    // reads right now (the stored setting did not reach this window).
    let logFile = "";
    const fresh = async () => {
      try {
        const v = await window.__TAURI__.core.invoke("loyd_poe2_log");
        logFile = typeof v === "string" ? v : "";
        return;
      } catch {}
      logFile = window.javaBridge?.getSetting?.("loyd.poe2.logFile") || "";
    };
    const show = async () => {
      await fresh();
      logLine.textContent = logFile ? t("loyd.games.logFile", "PoE2 log: {p}").replace("{p}", logFile) : t("loyd.games.logNone", "PoE2 log: not found");
      // Found: "📁 Ordner ändern"; not found: "📁 Ordner auswählen".
      const k = logFile ? "loyd.games.logChange" : "loyd.games.logPick";
      pick.dataset.i18n = k;
      pick.textContent = t(k, logFile ? "📁 Change the folder" : "📁 Pick the folder");
      const v = window.javaBridge?.getSetting?.("loyd.poe2.dataStand") || "";
      line.textContent = v ? t("loyd.games.dataStand", "Data: {s}").replace("{s}", v) : t("loyd.games.dataNone", "Data: built in (not checked yet)");
    };
    btn.addEventListener("click", () => { window.javaBridge?.setSetting?.("loyd.poe2.dataCheck", String(Date.now())); line.textContent = t("loyd.games.dataChecking", "Checking …"); setTimeout(show, 6000); });
    about.append(h, line, btn);
    show();
    // 2.1.50 (NACHTEST 3b): the lines follow the language at once.
    window.i18n?.onChange?.(() => show());
    setInterval(() => { if (!about.hidden) show(); }, 1500);
  };
  // 2.1.32: a Mini-Info on each of our settings (loyd.tips.<part>.<name>).
  const addTips = () => {
    const parts = ["games", "update", "sound", "poe2Keys"].map((p) => `[data-i18n^="loyd.${p}."]`).join(",");
    for (const el of document.querySelectorAll(parts)) {
      const [, sec, name] = el.dataset.i18n.split(".");
      const key = `loyd.tips.${sec}.${name}`;
      const tip = window.i18n?.t?.(key, "");
      if (!tip || tip === key) continue;
      const target = el.closest("label") || el;
      if (target.title !== tip) { target.title = tip; target.dataset.i18nTitle = key; }
    }
  };
  const buildAll = () => {
    build(); buildMeter(); buildOptions(); buildPoe2More(); buildSound(); buildReset(); buildUpdate(); buildData();
    addTips();
    let pending = 0;
    new MutationObserver(() => { clearTimeout(pending); pending = setTimeout(addTips, 300); }).observe(document.body, { childList: true, subtree: true });
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", buildAll);
  else buildAll();
})();
