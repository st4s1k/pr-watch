// ---------- the tour's Menu-bar panel chapter: line 1's buttons, the state, each tile with its list, the menu's rows ----------
// The maintainer (2026-10-09): "doesn't cover the whole app", then "go, queue them" to "Menu-bar panel: its own short
// walk, shown only in the desktop app". Walked only in the menu-bar icon's panel (where: ui/tourplace/), top to bottom:
// Power, the picker and Check now, the state, a new release's note, then each tile, picked while its stop shows (tile:
// ui/tourtile/) and lit with its list, then the switches and the menu's rows. A list with nothing in it shows one
// example row, drawn by the panel's own row (index.html's panelLists, mineState and litOnPage; ui/tourchapters/'
// tourPr). The rest of a stop's shape is in ui/tourchapters/, which takes this chapter as its fifth. The panel is as
// tall as its page (panelSize): a stop with no room above or below it for the whole card (the switches) makes the page
// as tall as the card needs under it, until the next stop or the tour's end (room()).
const tourMenuBarChapter = (() => {
  const ago = seconds => new Date(Date.now() - seconds * 1e3).toISOString();
  const SAMPLES = {                                     // what each tile's row takes: one PR in its state
    me: () => tourPr(),
    reviewing: () => Object.assign(tourPr(), {turn: "reviewing", lock: {step: 3, of: 6}, background: {phase: "reviewing", begun: true}}),
    queued: () => ({pr: Object.assign(tourPr(), {stub: true}), n: 1}),
    mine: () => (pr => ({pr, s: mineState(pr)}))(Object.assign(tourPr(), {current: true, ci: {state: "green"}, review: {head: "abc1234",
      reviewedAt: ago(3600), fixed: [], findings: [{id: "f1", file: "src/payments/retry.py", line: 48, problem: "The retry never stops."}]},
      mineState: {kind: "findings", word: "1 finding", colour: "amber", rank: 0, needs: true, when: `#123 \u00b7 ${when(ago(3600))}`}})),   // as prw says it (pr.mineState)
  };
  // a tile's stop: the tile and its list lit; an empty list: an example list under the tiles (shown: not shut down),
  // its tag after the repo
  const tile = (id, title, text, say) => ({tile: id, title, text,
    at: [`#panelBody [data-tile="${id}"]`, "#panelBody .pcap", "#panelBody .plist", "#panelBody .pnote"],
    example: {say, in: "#panelBody .ptiles", tagAfter: ".pr > .tag",
      empty: () => litOnPage(document.querySelector("#panelBody .ptiles")) && !panelLists()[id].list.length,
      draw: () => `<div class="plist">${panelLists()[id].row(SAMPLES[id]())}</div>`,
      put: el => document.querySelector("#panelBody .ptiles").after(el)}});

  function room(lit, card) {                            // tourSpot's lit box and whole card (none: the tour ended) → the
    if (!PANEL) return innerHeight;                      // panel's height for it, in the page's terms
    const page = document.getElementById("page"), had = page.style.minHeight, y = scrollY;
    page.style.minHeight = "";                            // its own height, measured before anything paints
    const base = page.offsetHeight, at = lit && {left: lit.left, top: lit.top + y, bottom: lit.bottom + y};
    const need = at && !tourSpot.spot(at, card, {width: innerWidth, height: base}).whole ? Math.ceil(tourSpot.under(at, card)) : 0;
    page.style.minHeight = need > base ? need + "px" : "";
    if (scrollY !== y) scrollTo(scrollX, y);              // a panel the screen caps keeps where you scrolled it
    if (page.style.minHeight !== had) panelSize();
    return Math.max(base, need);
  }

  return {id: "panel", name: "Menu-bar panel", where: "panel", room, stops: [
    // line 1, left to right; the state under it
    {at: "#powerBtn", title: "Power.", text: "Shuts PR Watch down after it asks. Nothing runs until you power it on."},
    {at: "#everyBtn", title: "Time between checks.", text: "Pick the time between checks. Its menu also sets your working hours."},
    {at: "#runBtn", title: "Check now.", text: "It reads GitHub right away."},
    {at: ["#chip", "#needsYou .needsyou"], title: "The state.", text: "When it last read GitHub, or what stops it. Then what needs your call."},
    {at: "#chip", title: "Check steps.", text: "Click to see each repo's read and what the check did."},
    {at: "#panelBody .pupd", title: "Update.", text: "A new release shows here. Update asks first, then installs and restarts."},
    // the tiles, left to right, each with its list
    tile("me", "Your turn.", "PRs waiting for you, smallest first. Click a row to open it on GitHub.", "nothing waits for you right now."),
    tile("reviewing", "Reviewing.", "The reviews running now, each at its step. Stop ends one.", "no review runs right now."),
    tile("queued", "Queued.", "What reviews next, in order. The arrows move a PR up or down.", "nothing is queued right now."),
    tile("mine", "My PRs.", "Your open PRs and what their private review found.", "you have no open PR right now."),
    // the menu's rows, top to bottom
    {at: "#panelSwitches", title: "Switches.", text: "Automatic review, notifications and your own PRs' switches, at hand."},
    {at: "#panelFoot > .pgroup:nth-child(2)", title: "The menu.", text: "Errors opens here in the panel. The others open the app's window."},
    {at: "#panelQuit", title: "Quit.", text: "Stops checks, reviews and updates until you open PR Watch again."},
  ]};
})();
