/*
  loyd.gg Overlay: our own icon set (2.1.36), line icons on a 24 px grid,
  drawn for this app (no brand symbols). LoydIco("boss") gives the SVG as
  text; elements with data-ico="boss" get theirs put in front by
  LoydIco.apply(). Emojis stay only where they are content.

  Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
  Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.
*/
(function () {
  const P = {
    quest: '<circle cx="12" cy="12" r="9"/><path d="M15.6 8.4l-2.1 5.1-5.1 2.1 2.1-5.1z"/>',
    boss: '<path d="M5 3.5l2.6 4.4M19 3.5l-2.6 4.4"/><path d="M6 11.5a6 6 0 0 1 12 0v2.7l-2 1.8V20H8v-4l-2-1.8z"/><path d="M9.3 12.6h.01M14.7 12.6h.01" stroke-width="2.8"/><path d="M11 20v-2.2M13 20v-2.2"/>',
    // Umbau 3: the gems overlay – a cut stone, drawn here.
    gem: '<path d="M12 2.5l5.8 4.2v10.6L12 21.5l-5.8-4.2V6.7z"/><path d="M6.2 6.7L12 10.4l5.8-3.7M12 10.4v11.1"/>',
    build: '<path d="M12 2.6l8.1 4.7v9.4L12 21.4l-8.1-4.7V7.3z"/><path d="M12 8.2l3.3 1.9v3.8L12 15.8l-3.3-1.9v-3.8z"/>',
    tree: '<circle cx="12" cy="5" r="2.3"/><circle cx="5.5" cy="18.5" r="2.3"/><circle cx="18.5" cy="18.5" r="2.3"/><path d="M11 7.1l-4.4 9.2M13 7.1l4.4 9.2M7.8 18.5h8.4"/>',
    times: '<circle cx="12" cy="13.5" r="7.8"/><path d="M12 9.5v4l2.8 1.9M9.6 2.5h4.8M12 2.5v3.2M18.6 6.4l1.4-1.4"/>',
    endgame: '<path d="M12 2.8l7.4 9.2-7.4 9.2-7.4-9.2z"/><path d="M12 8.3l3 3.7-3 3.7-3-3.7z"/>',
    features: '<path d="M11 3.2l1.9 5.4 5.4 1.9-5.4 1.9L11 17.8l-1.9-5.4-5.4-1.9 5.4-1.9z"/><path d="M18.5 14.5l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8z"/>',
    book: '<path d="M4.5 5.2A2.2 2.2 0 0 1 6.7 3H19v14.6H6.7a2.2 2.2 0 0 0-2.2 2.2z"/><path d="M4.5 19.8A2.2 2.2 0 0 0 6.7 22H19v-4.4"/><path d="M8.5 7.5h6.5M8.5 11h4"/>',
    search: '<circle cx="10.8" cy="10.8" r="6.6"/><path d="M15.8 15.8l4.7 4.7"/>',
    vendor: '<path d="M4 9.2L5.6 4h12.8L20 9.2"/><path d="M4 9.2h16v1.6a2.7 2.7 0 0 1-5.3.7 2.7 2.7 0 0 1-5.4 0A2.7 2.7 0 0 1 4 10.8z"/><path d="M5.6 13.4V20h12.8v-6.6M10 20v-4h4v4"/>',
    gear: '<path d="M7 8.5a5 5 0 0 1 10 0V21H7z"/><path d="M10 3.5h4M9.3 13h5.4v4H9.3z"/>',
    bug: '<rect x="7.2" y="7" width="9.6" height="13.5" rx="4.8"/><path d="M12 11v9.5M9.4 4l1.4 2.6M14.6 4l-1.4 2.6M3 12.5h4.2M16.8 12.5H21M4.2 7.4l3.1 2M19.8 7.4l-3.1 2M4.2 18.6l3.1-2M19.8 18.6l-3.1-2"/>',
    settings: '<circle cx="12" cy="12" r="3.1"/><path d="M12 2.8v2.6M12 18.6v2.6M2.8 12h2.6M18.6 12h2.6M5.5 5.5l1.9 1.9M16.6 16.6l1.9 1.9M5.5 18.5l1.9-1.9M16.6 7.4l1.9-1.9"/><circle cx="12" cy="12" r="6.4"/>',
    phone: '<rect x="7" y="2.5" width="10" height="19" rx="2.6"/><path d="M10.8 18.4h2.4"/>',
    share: '<circle cx="6.2" cy="12" r="2.5"/><circle cx="17.8" cy="5.8" r="2.5"/><circle cx="17.8" cy="18.2" r="2.5"/><path d="M8.4 10.8l7.2-3.8M8.4 13.2l7.2 3.8"/>',
    auto: '<path d="M13.4 2.5L5.2 13.6h6.2l-1 7.9 8.4-11.3h-6.3z"/>',
    check: '<path d="M5 12.6l4.4 4.4L19 7.4"/>',
    down: '<path d="M6.5 9.5l5.5 5.5 5.5-5.5"/>',
    right: '<path d="M9.5 6.5l5.5 5.5-5.5 5.5"/>',
    close: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>',
    plus: '<path d="M12 5.5v13M5.5 12h13"/>',
    minus: '<path d="M5.5 12h13"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5.6M12 7.6v.2"/>',
    help: '<circle cx="12" cy="12" r="9"/><path d="M9.6 9.6a2.5 2.5 0 1 1 3.4 2.3c-.6.3-1 .9-1 1.6v.6M12 17v.2"/>',
    folder: '<path d="M3 6.6A1.6 1.6 0 0 1 4.6 5H9l2 2.5h8.4A1.6 1.6 0 0 1 21 9.1v9.3a1.6 1.6 0 0 1-1.6 1.6H4.6A1.6 1.6 0 0 1 3 18.4z"/>',
    globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3.2 3.6 3.2 14.4 0 18M12 3c-3.2 3.6-3.2 14.4 0 18"/>',
    filter: '<path d="M4 5h16l-6.2 7.6V19l-3.6 2v-8.4z"/>',
    star: '<path d="M12 3.4l2.6 5.4 5.9.8-4.3 4.1 1 5.9L12 16.8l-5.2 2.8 1-5.9-4.3-4.1 5.9-.8z"/>',
    crown: '<path d="M3.5 8.2l4.2 4 4.3-7 4.3 7 4.2-4-1.6 10.8H5.1z"/>',
    warn: '<path d="M12 3.6l9.4 16.4H2.6z"/><path d="M12 10v4.4M12 17v.2"/>',
    recap: '<path d="M4.5 20V11M10 20V4.5M15.5 20v-7.5M21 20H3"/>',
    play: '<path d="M7.5 4.6v14.8L19 12z"/>',
    pause: '<path d="M8.5 5v14M15.5 5v14"/>',
    flag: '<path d="M5.5 21V4M5.5 4.5h11l-2 4 2 4h-11"/>',
    reset: '<path d="M4.5 12.5a7.5 7.5 0 1 0 2.3-5.6M4.5 4.5v4h4"/>',
    link: '<path d="M14 4h6v6M20 4l-8.6 8.6M18 14v4.8a1.2 1.2 0 0 1-1.2 1.2H5.2A1.2 1.2 0 0 1 4 18.8V7.2A1.2 1.2 0 0 1 5.2 6H10"/>',
    skull: '<path d="M5 11a7 7 0 0 1 14 0v3.2l-2 1.5V20H7v-4.3L5 14.2z"/><path d="M9.4 11.6h.01M14.6 11.6h.01" stroke-width="2.8"/><path d="M11 20v-2M13 20v-2"/>',
    pin: '<path d="M12 21s-6.4-5.9-6.4-11a6.4 6.4 0 0 1 12.8 0c0 5.1-6.4 11-6.4 11z"/><circle cx="12" cy="10" r="2.3"/>',
    up: '<path d="M12 19.5v-15M6 10.5l6-6 6 6"/>',
    box: '<rect x="4.5" y="4.5" width="15" height="15" rx="4"/>',
    copy: '<rect x="8.5" y="8.5" width="11.5" height="11.5" rx="2"/><path d="M15.5 8.5V5.2A1.2 1.2 0 0 0 14.3 4H5.2A1.2 1.2 0 0 0 4 5.2v9.1a1.2 1.2 0 0 0 1.2 1.2h3.3"/>',
    loot: '<path d="M4 9.5h16l-1.5 10.5H5.5z"/><path d="M8.5 9.5V7a3.5 3.5 0 0 1 7 0v2.5"/>',
    map: '<path d="M3.5 6.5l5.5-2.5 6 2.5 5.5-2.5v13.5l-5.5 2.5-6-2.5-5.5 2.5z"/><path d="M9 4v13.5M15 6.5V20"/>',
    item: '<path d="M7 3.5h10l3.5 5L12 20.5 3.5 8.5z"/><path d="M3.5 8.5h17M9.5 3.5L12 8.5l2.5-5"/>',
    key: '<rect x="2.5" y="6.5" width="19" height="11" rx="2.5"/><path d="M6.5 10.5h.01M10 10.5h.01M13.5 10.5h.01M17.5 10.5h.01M7.5 14h9" stroke-width="2.2"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2.4M12 19.1v2.4M2.5 12h2.4M19.1 12h2.4M5.3 5.3l1.7 1.7M17 17l1.7 1.7M5.3 18.7L7 17M17 7l1.7-1.7"/>',
    hand: '<path d="M8.5 11V5.2a1.6 1.6 0 0 1 3.2 0V10M11.7 10V3.8a1.6 1.6 0 0 1 3.2 0V10M14.9 10V5.6a1.6 1.6 0 0 1 3.2 0v8.2A7.2 7.2 0 0 1 10.9 21H10a6 6 0 0 1-4.6-2.2l-3-3.7a1.6 1.6 0 0 1 2.4-2l2.5 2.4V8.4a1.6 1.6 0 0 1 3.2 0V11"/>',
  };
  function LoydIco(name, cls) {
    const p = P[name];
    if (!p) return "";
    return `<svg class="ico${cls ? " " + cls : ""}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${p}</svg>`;
  }
  LoydIco.names = Object.keys(P);
  /** Puts each [data-ico] element's icon in front of its text (once). */
  LoydIco.apply = function (root) {
    for (const el of (root || document).querySelectorAll("[data-ico]")) {
      if (el.dataset.icoOn === el.dataset.ico) continue;
      const old = el.querySelector(":scope > svg.ico");
      if (old) old.remove();
      el.insertAdjacentHTML("afterbegin", LoydIco(el.dataset.ico));
      el.dataset.icoOn = el.dataset.ico;
    }
  };
  window.LoydIco = LoydIco;
})();
