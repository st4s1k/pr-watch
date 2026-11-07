// ---------- sidechat: a ticket's chat beside the card, in the side column's place (spec: dev/specs/card-redesign.md, round 12) ----------
// A card's Chat button (ui/ticketchat/ fills `.cbchat[data-chatkey]` in the bar) opens one chat at a time in this pane,
// the last child of `.grid`: `.grid.chatting` hides the side column and the pane takes its cell, sticky. Under 820 px the
// pane is a bottom sheet over the lower half (`body.chatsheet`), and the page scrolls so the card's button stays in view.
// × in its head, Escape or the same Chat button closes it and gives the focus back to the button; leaving My PRs closes it
// too. The pane is outside #prs: My PRs' redraws never touch it, so an open chat keeps its draft, cursor and scroll.
// Ask › on a card's row (ui/askrow/) opens the ticket's chat with that row quoted above the box: ask() keeps the quote
// per ticket while the page lives, the box's × or a send drops it (unquote()), and askRow.mark() edges the asked row.
// The chat itself is ticketChat.pane(key, onClose, quote, onUnquote) (ui/ticketchat/). Loads with My tickets' part (pages.py).
const sideChat = (() => {
  const {render} = htmPreact;
  const SHEET = "(max-width: 820px)", MINE = /^#my-prs(\/|$)/;
  let shown = "", opener = null;                        // the ticket whose chat is open, and the button that opened it
  const quotes = new Map();                             // ticket key => {id, head, words}: the row its box quotes

  const pane = () => document.getElementById("sideChat");
  const buttons = key => [...document.querySelectorAll(".cbchat[data-chatkey]")].filter(b => !key || b.dataset.chatkey === key);
  const sheet = () => window.matchMedia(SHEET).matches;

  function pressed() {                                  // each button says whether its chat is the open one
    for (const button of buttons()) button.setAttribute("aria-pressed", String(button.dataset.chatkey === shown));
  }

  function made() {                                     // the pane, made once, the grid's last child
    let el = pane();
    if (el) return el;
    el = document.createElement("aside");
    el.className = "sidechat"; el.id = "sideChat"; el.hidden = true; el.setAttribute("aria-label", "Ticket chat");
    document.querySelector(".grid").appendChild(el);
    return el;
  }

  function fitTo(el) {                                  // a side column (this pane, ui/ticketside/'s) ends one page-end padding above the window's bottom, from where it stands now
    const cell = document.querySelector(".grid > .prsbox");   // the cell's top, not the column's: sticky moves it
    if (!el || el.hidden || !cell || sheet()) return el && el.style.removeProperty("--chat-h");
    const gap = Number.parseFloat(getComputedStyle(el).getPropertyValue("--cols-gap")) || 16;   // the stick gap: the least top
    const top = Math.max(cell.getBoundingClientRect().top, gap);
    const below = Math.max(gap, Number.parseFloat(getComputedStyle(cell.closest(".wrap") || document.body).paddingBottom) || 0);   // the page's own end padding: the column never reaches past the page's end
    el.style.setProperty("--chat-h", Math.max(200, window.innerHeight - below - top) + "px");
  }

  function follow(find) {                               // a column is fitted again on resize and scroll, one frame at a time
    let waiting = false;
    const again = () => {
      if (waiting) return;
      waiting = true;
      requestAnimationFrame(() => { waiting = false; fitTo(find()); });
    };
    window.addEventListener("resize", again, {passive: true});
    window.addEventListener("scroll", again, {passive: true});
  }

  function lift(from) {                                 // a phone: the card's button, or the asked row, just above the sheet
    const over = (from.closest(".acrow, .moitem") || from).getBoundingClientRect().bottom - window.innerHeight / 2 + 8;
    if (over > 0) window.scrollBy(0, over);
  }

  function open(key, from) {
    const el = made();
    sessionView.close();                                // one pane in the side column at a time
    shown = key; opener = from || null;
    render(ticketChat.pane(key, close, quotes.get(key), () => unquote(key)), el);   // keyed by the ticket: another ticket starts a fresh chat
    el.hidden = false;
    document.querySelector(".grid").classList.add("chatting");
    document.body.classList.toggle("chatsheet", sheet());
    fit();
    pressed();
    const box = el.querySelector("textarea");
    if (box) box.focus({preventScroll: true});
    if (sheet() && from) lift(from);
  }

  function close() {
    const el = pane();
    if (!shown || !el) return;
    const key = shown, from = opener && opener.isConnected ? opener : buttons(key)[0];
    shown = ""; opener = null;
    render(null, el); el.hidden = true;                 // unmounted: it reads nothing while closed; the draft is kept by its box
    document.querySelector(".grid").classList.remove("chatting");
    document.body.classList.remove("chatsheet");
    pressed();
    if (from) from.focus({preventScroll: true});
    ticketChat.refresh();                               // the dot is read again: what you saw is not new
  }

  function ask(key, from, quote) {                      // Ask › on a row: its chat opens (or is drawn again) with the row quoted
    quotes.set(key, quote);
    open(key, from);
    askRow.mark();
  }

  function unquote(key) {
    quotes.delete(key);
    if (shown === key) render(ticketChat.pane(key, close, undefined, () => unquote(key)), pane());
    askRow.mark();
  }

  const toggle = (key, from) => key === shown ? close() : open(key, from);

  window.addEventListener("keydown", e => {            // on the way up: the card's ⋯ menu, a sheet or a dialog on top closes first
    if (e.key === "Escape" && shown && !e.defaultPrevented) { e.preventDefault(); close(); }
  });
  const fit = () => fitTo(pane());
  follow(pane);
  window.addEventListener("hashchange", () => { if (shown && !MINE.test(location.hash)) close(); });
  window.matchMedia(SHEET).addEventListener("change", e => { if (shown) { document.body.classList.toggle("chatsheet", e.matches); fit(); } });

  return {open, close, toggle, ask, fitTo, follow, quoted: () => [...quotes.values()].map(q => q.id), openKey: () => shown};
})();
