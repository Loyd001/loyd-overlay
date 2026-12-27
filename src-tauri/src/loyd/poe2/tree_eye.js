// loyd.gg Overlay — 2.4.0: runs inside loyd.gg's tree page in the tree window (wins.rs) and says to our frame around it
// only whether something is to be seen there: "ok" or "leer". It reads nothing else and changes nothing.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.
(() => {
  if (window.top === window || window.parent !== window.top || location.origin !== "https://loyd.gg") return;
  let n = 0;
  const look = () => {
    // The page has other, hidden canvases too: any that is really to be seen.
    const b = document.body, c = b && [...b.querySelectorAll("canvas")].some((x) => x.clientWidth > 50 && x.clientHeight > 50), load = b && b.querySelector("#p2bload");
    // The tree drawn (its „Lädt …“ gone), or a page with real content – so a new design of the page counts too.
    const ok = !!(c && (!load || load.hidden)) || !!(b && !load && document.readyState === "complete" && b.innerText.trim().length > 400);
    window.parent.postMessage({ loydBaum: ok ? "ok" : "leer" }, "*");
    if (!ok && ++n < 240) setTimeout(look, 500);
  };
  look();
})();
