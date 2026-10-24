// ---------- The PR bands: each folds at its heading; a long one shows one line per PR ----------
// The maintainer (2026-10-08) picked it from the layouts investigation, then "yes" to panel 3 of the mockup
// layouts-picked. A band's heading is one button: a grey caret (ui/caret/; mockups/carets, column A, the maintainer
// 2026-10-12: "carret lgtm"), the band's name and count, Fold on the right; folded,
// only the heading stays, with "· nothing needs you" where that is true and Show <n>. Each band stays as you left it,
// also across reloads (kept in the browser, as the tab). Your turn and Ready keep two lines per PR; Author's turn,
// Reviewing now, Queued (the app's move, in the review queue's order), Quiet and Not reviewed show one line per PR
// (prRow.line) past MANY PRs or when the bands' column is
// narrower than NARROW px (a phone, a window under about 650 px, or one under about 1050 px with the side column). A
// click on a line, its caret before its title, off its "#97 ↗", opens its card in place; a click anywhere on that
// card's row, its title too, off its links and buttons, makes it a line again, and so does Escape, the last opened
// first (ui/foldlast/). Each row's button lies behind its words (prRow.button()). The card a link or Next names opens,
// with its band, once: fold it again and it stays folded; a band opened so is not kept for the next reload. No density
// switch. The page's esc, prRow (ui/prrow/) and cardFocus (ui/cardfocus/).
const bandFold = (() => {
  const MANY = 4;                                       // past this many PRs, a band shows one line each
  const NARROW = 600;                                   // px of the bands' column: the wide line's 444 px and a 150 px title
  const SLACK = 16;                                     // px more before narrow turns wide again: a scroll bar's coming and going
  const STORE = "prwatch.bands";
  const CALM = "nothing needs you";
  // each band, in page order: its heading, its class, drawn when empty, folded at first, one line per PR when long,
  // its PRs' row (the caller's card or quiet row; Not reviewed rows are cards: Review now runs Comments only on them), the words when empty, what its folded heading says
  const BANDS = {
    me: {title: "Your turn", cls: "me", always: true, shut: false, oneLine: false, row: "card", empty: "☀︎ Nothing needs you right now", said: ""},
    ready: {title: "Ready for your approval", cls: "ready", shut: false, oneLine: false, row: "card", said: ""},
    reviewing: {title: "Reviewing now", cls: "reviewing", shut: false, oneLine: true, row: "card", said: ""},   // one may wait for your answer
    queued: {title: "Queued", cls: "queued", shut: false, oneLine: true, row: "card", said: CALM},   // the app moves it on: who moves it on decides the band
    author: {title: "Author's turn", cls: "author", shut: false, oneLine: true, row: "card", said: CALM},
    done: {title: "Quiet", cls: "quiet", shut: true, oneLine: true, row: "quiet", said: CALM},
    skipped: {title: "Not reviewed", cls: "quiet skipped", shut: true, oneLine: true, row: "card", said: "a rule in ⚙ Settings leaves them out"},
  };
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const opened = new Set();                             // "web#80": lines opened as cards, until a reload
  const shown = new Set();                              // bands a link or Next opened, until a reload or your Fold
  let folds = null;                                     // {author: true, done: false}: the bands you folded or opened
  let link = null, round = "", pending = new Set();     // the last link (an object) and round card named; those not yet opened
  let room = null, drawnNarrow = false, watching = false;   // the bands' column, as last drawn; the resize listener

  function kept() {
    if (folds) return folds;
    try { const read = JSON.parse(localStorage.getItem(STORE)); folds = read && typeof read === "object" && !Array.isArray(read) ? read : {}; }
    catch (e) { folds = {}; }
    return folds;
  }
  const shut = band => !shown.has(band) && (band in kept() ? !!folds[band] : BANDS[band].shut);
  function set(band, folded) {                          // you folded or opened it: kept for the next reload
    shown.delete(band);
    kept()[band] = folded;
    try { localStorage.setItem(STORE, JSON.stringify(folds)); } catch (e) { /* storage off: kept until a reload */ }
  }
  const narrow = () => !!room && room.clientWidth > 0 && room.clientWidth < NARROW + (drawnNarrow ? SLACK : 0);

  // before each draw: wanted, the page's link to a card ({name, pr, ...}, a new object for each link); roundKey
  // ("web#80"), the card Next's round is on. A new link or a new round card opens with its band, once
  function want(wanted, roundKey) {
    if (wanted !== link) { link = wanted; if (cardFocus.key(wanted)) pending.add(cardFocus.key(wanted)); }
    if (roundKey !== round) { round = roundKey; if (roundKey) pending.add(roundKey); }
    pending = new Set([...pending].filter(k => k === cardFocus.key(link) || k === round));
  }

  function heading(name, n, folded) {                   // one button: the caret, the name, n PRs, Fold or Show <n>
    const {title, said} = BANDS[name], words = n ? said : CALM;
    return `<h2><button class="bandfold" data-bandfold="${name}" aria-expanded="${!folded}">`
      + `${caretUi.html(!folded)}<span class="btitle">${esc(title)}</span><span class="n">${n || ""}</span>`
      + (folded && words ? `<span class="bsaid">· ${esc(words)}</span>` : "")
      + `<span class="bfw">${folded ? `Show${n ? " " + n : ""}` : "Fold"}</span></button></h2>`;
  }
  function band(name, list, rowOf) {
    const {cls, oneLine, row, empty = ""} = BANDS[name];
    for (const pr of list.filter(pr => pending.has(keyOf(pr)))) {
      pending.delete(keyOf(pr)); opened.add(keyOf(pr)); if (shut(name)) shown.add(name);
    }
    const folded = shut(name), lines = oneLine && (list.length > MANY || drawnNarrow);
    const card = rowOf[row], shape = pr => !lines ? card(pr) : opened.has(keyOf(pr)) ? prRow.opened(pr, card(pr)) : prRow.line(pr, card(pr));
    const rows = folded ? "" : !list.length ? `<div class="clear">${empty}</div>` : list.map(shape).join("");
    const look = lines ? (drawnNarrow ? " lines narrow" : " lines") : "";
    const rowsStyle = folded ? "" : ` style="--fold-rows:${list.length || 1}"`;   // the open band's line runs along its rows (ui/foldpiece/foldindent.css)
    return `<div class="band ${cls}${folded ? " shut" : ""}${look}" data-band="${name}"${rowsStyle}>${heading(name, list.length, folded)}${rows}</div>`;
  }
  // the tour's example of a band with no PR now (ui/tourchapters/): open, with the one row given; put: into its place
  // among the bands drawn in box, before the ones after it and what follows the bands
  const sample = (name, row) => `<div class="band ${BANDS[name].cls}" data-band="${name}" style="--fold-rows:1">${heading(name, 1, false)}${row}</div>`;
  function put(box, el, name) {
    const order = Object.keys(BANDS), at = order.indexOf(name);
    box.insertBefore(el, [...box.children].find(child => !child.dataset.band || order.indexOf(child.dataset.band) > at) || null);
  }
  // lists: each band's PRs, in order ({me: [...], ready: [...], ...}); rowOf: {card(pr), quiet(pr)}, a PR's HTML;
  // box: the element the bands go in, measured before they are drawn
  function html(lists, rowOf, box) {
    room = box; drawnNarrow = narrow();
    return Object.keys(BANDS).filter(name => (lists[name] || []).length || BANDS[name].always)
      .map(name => band(name, lists[name] || [], rowOf)).join("");
  }

  function refocus(e, selector) {                       // a key's press: the keyboard stays on it, drawn again
    const el = e.detail === 0 && document.querySelector(selector);
    if (el) el.focus({preventScroll: true});
  }
  // a line's card, opened or folded: drawn again, the keyboard on its row's button; the last opened folds again with
  // Escape
  function show(key, id, open, e, redraw) {
    const cardButton = `#${CSS.escape(id)} .prow > .caret`, lineButton = `#${CSS.escape(id)} > .caret`;
    if (open) { opened.add(key); foldLast.opened(id, () => foldLast.showing(cardButton) && (show(key, id, false, {detail: 0}, redraw), true)); }
    else { opened.delete(key); foldLast.folded(id); }
    redraw(); refocus(e, open ? cardButton : lineButton);
  }
  // after each draw: a heading folds or opens its band; a line opens its card; that card's row makes it a line again;
  // a resize that takes the column across NARROW draws the bands again
  function bind(root, redraw) {
    if (!watching) { watching = true; addEventListener("resize", () => { if (room.querySelector("[data-bandfold]") && narrow() !== drawnNarrow) redraw(); }); }
    root.querySelectorAll("[data-bandfold]").forEach(button => {
      const name = button.dataset.bandfold;
      button.onclick = e => { set(name, !shut(name)); redraw(); refocus(e, `[data-bandfold="${name}"]`); };
    });
    // a fold redraws in place while its click still bubbles: the same node is a line by then (ui/inplace/), so a
    // click the card's row took must not open it again
    root.querySelectorAll("[data-oneline]").forEach(row => row.onclick = e => {
      if (!e.defaultPrevented && !e.target.closest("a, [data-map]")) show(row.dataset.oneline, row.id, true, e, redraw);   // its number opens GitHub, its Map › the map
    });
    root.querySelectorAll(".band.lines > :not(.onerow) .prow > .caret").forEach(button => {
      const prow = button.parentElement, card = prow.closest(".band > *"), [, repo, number] = card.id.match(/^pr-(.+)-(\d+)$/) || [];
      if (repo) prow.onclick = e => {
        if (!e.target.closest("a, button:not(.caret), input, textarea") && !prRow.selecting(prow)) { e.preventDefault(); show(`${repo}#${number}`, card.id, false, e, redraw); }
      };
    });
  }

  return {want, html, bind, set, sample, put};
})();
