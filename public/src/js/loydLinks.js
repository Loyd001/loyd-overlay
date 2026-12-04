// loyd.gg Overlay — links on buttons marked `data-loyd-url` (the loyd.gg
// button, About's links), opened in the browser. Wired here rather than with
// inline `onclick`, which the window's content security policy only allows
// for the handlers it lists by hash (app.rs the_csp_allows_every_inline_handler).
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
(function wireLoydLinks() {
  const wire = () => {
    for (const el of document.querySelectorAll("[data-loyd-url]")) {
      if (el.dataset.loydWired) continue;
      el.dataset.loydWired = "1";
      el.addEventListener("click", () => window.javaBridge?.openBrowser?.(el.dataset.loydUrl));
    }
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", wire);
  else wire();
})();
