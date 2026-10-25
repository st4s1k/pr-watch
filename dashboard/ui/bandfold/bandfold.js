// ---------- The PR bands: each folds at its heading; the waiting ones show each PR as a closed row ----------
// The maintainer picked it (2026-10-08, mockup layouts-picked, panel 3). A band's heading is one button: the caret
// (ui/caret/), the name and count, Fold; folded, only the heading stays, with "· nothing needs you" where that is true
// and Show <n>. Each band stays as you left it, across reloads (kept in the browser). Your turn and Ready keep their
// cards open; the others show each PR as a closed two-line row at any length (prRow.line), 2026-10-24: "why should the
// content be visible by default". A click on a row, off its links and menu, opens its card in place; a click on that
// card's row, or Escape (ui/foldlast/), closes it. The card a link or Next names opens, with its band, once.
// The page's esc, prRow (ui/prrow/) and cardFocus (ui/cardfocus/).
const bandFold = (() => {
  const STORE = "prwatch.bands";
  const CALM = "nothing needs you";
  // each band, in page order: its heading, its class, drawn when empty, folded at first, closed rows,
  // its PRs' row (the caller's card or quiet row; Not reviewed rows are cards: Review now runs Comments only on them), the words when empty, what its folded heading says
  const BANDS = {
    me: {title: "Your turn", cls: "me", always: true, shut: false, lines: false, row: "card", empty: "☀︎ Nothing needs you right now", said: ""},
    ready: {title: "Ready for your approval", cls: "ready", shut: false, lines: false, row: "card", said: ""},
    reviewing: {title: "Reviewing now", cls: "reviewing", shut: false, lines: true, row: "card", said: ""},   // one may wait for your answer
    queued: {title: "Queued", cls: "queued", shut: false, lines: true, row: "card", said: CALM},   // the app moves it on: who moves it on decides the band
    author: {title: "Author's turn", cls: "author", shut: false, lines: true, row: "card", said: CALM},
    done: {title: "Quiet", cls: "quiet", shut: true, lines: true, row: "quiet", said: CALM},
    skipped: {title: "Not reviewed", cls: "quiet skipped", shut: true, lines: true, row: "card", said: "a rule in ⚙ Settings leaves them out"},
  };
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const opened = new Set();                             // "web#80": lines opened as cards, until a reload
  const shown = new Set();                              // bands a link or Next opened, until a reload or your Fold
  let folds = null;                                     // {author: true, done: false}: the bands you folded or opened
  let link = null, round = "", pending = new Set();     // the last link (an object) and round card named; those not yet opened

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
    const {cls, lines, row, empty = ""} = BANDS[name];
    for (const pr of list.filter(pr => pending.has(keyOf(pr)))) {
      pending.delete(keyOf(pr)); opened.add(keyOf(pr)); if (shut(name)) shown.add(name);
    }
    const folded = shut(name);
    const card = rowOf[row], shape = pr => !lines ? card(pr) : opened.has(keyOf(pr)) && !prRow.bare(card(pr)) ? prRow.opened(pr, card(pr)) : prRow.line(pr, card(pr));
    const rows = folded ? "" : !list.length ? `<div class="clear">${empty}</div>` : list.map(shape).join("");
        const rowsStyle = folded ? "" : ` style="--fold-rows:${list.length || 1}"`;   // the open band's line runs along its rows (ui/foldpiece/foldindent.css)
    return `<div class="band ${cls}${folded ? " shut" : ""}${lines ? " lines" : ""}" data-band="${name}"${rowsStyle}>${heading(name, list.length, folded)}${rows}</div>`;
  }
  // the tour's example of a band with no PR now (ui/tourchapters/): open, with the one row given; put: into its place
  // among the bands drawn in box, before the ones after it and what follows the bands
  const sample = (name, row) => `<div class="band ${BANDS[name].cls}" data-band="${name}" style="--fold-rows:1">${heading(name, 1, false)}${row}</div>`;
  function put(box, el, name) {
    const order = Object.keys(BANDS), at = order.indexOf(name);
    box.insertBefore(el, [...box.children].find(child => !child.dataset.band || order.indexOf(child.dataset.band) > at) || null);
  }
  // lists: each band's PRs, in order ({me: [...], ready: [...], ...}); rowOf: {card(pr), quiet(pr)}, a PR's HTML
  function html(lists, rowOf) {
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
    const cardButton = `#${CSS.escape(id)} .grow > .caret`, lineButton = `#${CSS.escape(id)} > .caret`;
    if (open) { opened.add(key); foldLast.opened(id, () => foldLast.showing(cardButton) && (show(key, id, false, {detail: 0}, redraw), true)); }
    else { opened.delete(key); foldLast.folded(id); }
    redraw(); refocus(e, open ? cardButton : lineButton);
  }
  // after each draw: a heading folds or opens its band; a line opens its card; that card's row makes it a row again
  function bind(root, redraw) {
    root.querySelectorAll("[data-bandfold]").forEach(button => {
      const name = button.dataset.bandfold;
      button.onclick = e => { set(name, !shut(name)); redraw(); refocus(e, `[data-bandfold="${name}"]`); };
    });
    // a fold redraws in place while its click still bubbles: the same node is a line by then (ui/inplace/), so a
    // click the card's row took must not open it again
    root.querySelectorAll("[data-oneline]").forEach(row => row.onclick = e => {
      if (!e.defaultPrevented && !e.target.closest("a, [data-map], .cbmore")) show(row.dataset.oneline, row.id, true, e, redraw);   // its number opens GitHub, its ⋯ its menu
    });
    // the redraw keeps a node across card and line, and with it the handlers set on it: a line's head must not keep
    // the folding one of its card, which would eat the click that opens it again
    root.querySelectorAll(".band.lines > .onerow .grow").forEach(head => { head.onclick = null; });
    root.querySelectorAll(".band.lines > :not(.onerow) .grow > .caret").forEach(button => {
      const head = button.parentElement, card = head.closest(".band > *"), [, repo, number] = card.id.match(/^pr-(.+)-(\d+)$/) || [];
      if (repo) head.onclick = e => {
        if (!e.target.closest("a, button:not(.caret), input, textarea, .cbmore") && !prRow.selecting(head)) { e.preventDefault(); show(`${repo}#${number}`, card.id, false, e, redraw); }
      };
    });
  }

  const closed = name => !!BANDS[name].lines;           // its PRs are closed rows
  return {want, html, bind, set, sample, put, closed};
})();
