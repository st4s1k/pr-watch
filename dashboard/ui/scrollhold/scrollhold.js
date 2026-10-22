// ---------- the page holds still: your scroll is yours ----------
// The maintainer, 2026-10-22: "I want my scroll to be mine and nothing else to affect it." A redraw, a ticking time or
// an update's reload must not move what you read. Only you, a link's card (once), Next and a fold you click move it.
// keep(fn) runs a draw: it notes the cards in view and where each is on the screen, and after the draw scrolls by what
// the first of them moved (a card above that was added, grew or changed band). At the very top nothing is held: you
// see news arrive. A draw that scrolls on purpose (a link's card, Next) says so with moved() and is left alone. An
// update's reload (reloadWhenStill) waits until you have not scrolled or typed for a while, then saves the view in
// sessionStorage and puts it back after the reload: the scroll, the folds you opened, what a part keeps in kept().
const scrollHold = (() => {
  const ANCHORS = '#prs [id^="pr-"], #prs [id^="mine-"], #prs [id^="merged-"], #prs [id^="ticket-"], #prs [data-band]';
  const VIEW = "prwatch.view", FRESH_MS = 60000;        // a view saved longer ago is not put back
  const settings = {stillMs: 4000};                     // how long without scrolling or typing counts as still
  let depth = 0, jumped = false, lastMove = Date.now(), checking = 0, own = -1;   // own: the scroll we made ourselves

  function find(a) {
    return a.id ? document.getElementById(a.id) : document.querySelector(`#prs [data-band="${CSS.escape(a.band)}"]`);
  }
  function seen() {                                     // three cards in view, the innermost, whole ones first, with their tops
    const shown = [...document.querySelectorAll(ANCHORS)].filter(el => {
      const r = el.getBoundingClientRect();
      return r.height > 0 && r.bottom > 0 && r.top < innerHeight;
    });
    const leaves = shown.filter(el => !shown.some(o => o !== el && el.contains(o)));
    const whole = el => el.getBoundingClientRect().top >= -1;   // a cut one may grow in the part above the screen
    return leaves.filter(whole).concat(leaves.filter(el => !whole(el))).slice(0, 3)
      .map(el => ({id: el.id, band: el.dataset.band, top: el.getBoundingClientRect().top}));
  }
  function correct(before) {                            // scroll by what the first card still drawn moved
    for (const a of before) {
      const el = find(a), r = el && el.getBoundingClientRect();
      if (!r || !r.height) continue;
      if (Math.abs(r.top - a.top) >= 1) { scrollBy({top: r.top - a.top, behavior: "instant"}); own = scrollY; }
      return;
    }
  }
  function keep(fn) {                                   // fn draws; what you read stays where it is on the screen
    if (depth > 0) return fn();
    const y0 = scrollY, before = y0 ? seen() : [];
    jumped = false; depth++;
    try { fn(); } finally { depth--; }
    if (y0 && !jumped) correct(before);              // a page that got shorter was clamped: still held
    restore();
  }
  const moved = () => { jumped = true; };               // a scroll on purpose inside a draw: left as it is

  ["scroll", "wheel", "keydown", "input", "pointerdown", "touchstart"].forEach(name =>   // our own correction is no move
    addEventListener(name, () => { if (name !== "scroll" || scrollY !== own) lastMove = Date.now(); }, {capture: true, passive: true}));

  const pathOf = d => { const host = d.parentElement && d.parentElement.closest("[id]");   // "pr-api-8:2": its host's id and place
    return host ? `${host.id}:${[...host.querySelectorAll("details")].indexOf(d)}` : ""; };
  function openFolds() { return [...document.querySelectorAll("details[open]")].map(pathOf).filter(Boolean); }
  function reopen(path) {
    const cut = path.lastIndexOf(":"), host = document.getElementById(path.slice(0, cut));
    const d = host && host.querySelectorAll("details")[Number(path.slice(cut + 1))];
    if (d) d.open = true;
  }

  function saved() {                                    // the view a reload left, while it is fresh
    try {
      const view = JSON.parse(sessionStorage.getItem(VIEW) || "null");
      return view && Date.now() - view.at < FRESH_MS ? view : null;
    } catch (e) { return null; }
  }
  const kept = name => (saved() || {keep: {}}).keep[name] || {};   // a part's own state, kept through the reload
  function restore() {                                  // once the cards are drawn: the folds, then the scroll
    const view = saved();
    if (!view || !document.querySelector(ANCHORS)) return;
    try { sessionStorage.removeItem(VIEW); } catch (e) { /* storage off */ }
    view.open.forEach(reopen);
    scrollTo({top: view.y, behavior: "instant"});
    correct(view.anchor ? [view.anchor] : []);
    own = scrollY;
  }

  function reloadWhenStill(ok, hold) {                  // ok(): nothing is open that a reload would lose; hold: what to keep
    if (checking) return;
    checking = setInterval(() => {
      if (Date.now() - lastMove < settings.stillMs || !ok()) return;
      clearInterval(checking);
      try {
        sessionStorage.setItem(VIEW, JSON.stringify({at: Date.now(), y: scrollY, anchor: seen()[0] || null, open: openFolds(), keep: hold}));
      } catch (e) { /* storage off: the reload lands at the top */ }
      location.reload();
    }, 1000);
  }
  return {keep, moved, reloadWhenStill, kept, restore, settings};
})();
