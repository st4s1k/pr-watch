// ---------- sessionview: one viewer for every session link, view only (look A of dev/mockups/session-view/) ----------
// A press on any `[data-session-view=<id>]` (ui/sessionlink/) opens the session's screen card (GET /session/<id>/screen,
// crates/features/pages) in a big dialog: the page's `.dialog` scrim dims the page, the card about 80% of the window wide and
// high. The side column and the ticket chat stay. Under 820 px it is a bottom sheet over the lower half (`body.viewsheet`), no
// dimming. The card refreshes itself every 2 s through htmx, which the page loads at the first open; an ended session's card has
// no refresh and is greyed. ×, Escape and a press on the dim area close it, and focus goes back to the link that opened it;
// the same link again closes it, another session's link switches it. Nothing here sends a key.
// Link in the Sessions sheet: the sheet gives way.
const sessionView = (() => {
  const SHEET = "(max-width: 820px)";
  const WORDS = {                                       // what the card is now: the header's label and the foot line
    live: ["View only · live", "Keys are not sent. Every 2 s while open."],
    ended: ["View only · ended", "The session ended. This is its last screen."],
    none: ["View only", "This session has no screen."],
  };
  let shown = "", opener = null, turn = 0, htmxReady = null;

  const pane = () => document.getElementById("sessionView");
  const sheet = () => window.matchMedia(SHEET).matches;

  function loadHtmx() {                                 // vendored, no build step: once, at the first open; null when it did not load
    if (!htmxReady) htmxReady = new Promise(done => {
      if (window.htmx) return done(window.htmx);
      const script = document.createElement("script");
      script.src = api.url("/vendor/htmx.js");
      script.onload = () => { window.htmx.config.historyEnabled = false; window.htmx.config.selfRequestsOnly = true; done(window.htmx); };
      script.onerror = () => done(null);
      document.head.appendChild(script);
    });
    return htmxReady;
  }

  async function read(id) {                             // the card, also a 404's "No screen for this session."
    try { return await api.html(`/session/${encodeURIComponent(id)}/screen`); }
    catch (failure) { return '<div class="screen none">The dashboard did not answer.</div>'; }
  }

  function shell() {                                    // the viewer's parts, touching no grid: the page's one, and the gallery's figures
    const el = document.createElement("aside");
    el.className = "sview";
    el.innerHTML = `<div class="svhead"><b class="svname"></b><span class="svlab"><i class="svdot"></i><span class="svlabt"></span></span>
      <span class="svg"></span><button type="button" class="svx" aria-label="Close"><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8"/></svg></button></div>
      <div class="svscreen" aria-live="off"></div><div class="svfoot"></div>`;
    el.querySelector(".svx").onclick = close;
    new MutationObserver(() => mark(el)).observe(el.querySelector(".svscreen"), {childList: true});   // htmx swaps the card: its state is read again
    return el;
  }
  function made() {                                     // the dialog, made once: the scrim (#sessionView) and the viewer in it
    let veil = pane();
    if (veil) return veil;
    veil = document.createElement("div");
    veil.id = "sessionView"; veil.className = "dialog svveil";
    const el = shell();
    el.setAttribute("role", "dialog"); el.setAttribute("aria-modal", "true");
    veil.append(el);
    veil.addEventListener("click", e => { if (e.target === veil) close(); });   // the dim area, not the dialog
    document.body.appendChild(veil);
    return veil;
  }

  function paint(el, state) {                           // the header's label and the foot line for live, ended or none
    el.dataset.state = state;
    el.querySelector(".svlabt").textContent = WORDS[state][0];
    el.querySelector(".svfoot").textContent = WORDS[state][1];
  }
  function mark(el) {                                   // what the card now in it says; none in it (loading, closed): as it is
    const card = el.querySelector(".screen");
    if (card) paint(el, card.classList.contains("none") ? "none" : card.classList.contains("ended") ? "ended" : "live");
  }

  async function open(id, name, from) {
    const veil = made(), el = veil.firstChild, mine = ++turn;
    shown = id; opener = from || null;
    el.querySelector(".svname").textContent = name;
    el.setAttribute("aria-label", `${name}, view only`);
    el.querySelector(".svscreen").textContent = "";
    veil.classList.add("open");
    document.body.classList.toggle("viewsheet", sheet());
    el.querySelector(".svx").focus({preventScroll: true});
    paint(el, "live");
    const text = await read(id);
    if (mine !== turn) return;                          // another session, or a close, came meanwhile
    el.querySelector(".svscreen").innerHTML = text;
    const htmx = await loadHtmx();
    if (htmx && mine === turn) htmx.process(el.querySelector(".svscreen"));   // the card's own refresh starts
  }

  function close() {
    const veil = pane();
    if (!shown || !veil) return;
    const from = opener && opener.isConnected ? opener : null;
    shown = ""; opener = null; turn++;
    veil.querySelector(".svscreen").textContent = "";   // unmounted: nothing refreshes while it is closed
    veil.classList.remove("open");
    document.body.classList.remove("viewsheet");
    if (from) from.focus({preventScroll: true});
  }

  document.addEventListener("click", e => {
    const link = e.target.closest("[data-session-view]");
    if (!link) return;
    e.preventDefault();
    const id = link.dataset.sessionView, name = (link.querySelector(".slname") || link).textContent.trim() || id;
    if (id === shown && !link.closest(".modal")) close(); else void open(id, name, link);   // in a sheet: it only opens
  });
  window.addEventListener("keydown", e => {            // on the way up: a sheet or a dialog on top closes first
    if (e.key === "Escape" && shown && !e.defaultPrevented) { e.preventDefault(); close(); }
  });
  window.matchMedia(SHEET).addEventListener("change", e => { if (shown) document.body.classList.toggle("viewsheet", e.matches); });

  // the gallery: the viewer with a card in it, as the server answers (crates/features/pages/templates/session_screen.html), no fetch
  const SCREEN = '<pre class="screen-text"><span class="fg2 bold">● running tests</span>\n  <span class="fg1">1 failed</span>, <span class="dim">42 passed</span>\n</pre>';
  const draw = (el, {name, card}) => {
    const view = shell();
    view.querySelector(".svname").textContent = name;
    view.querySelector(".svscreen").innerHTML = card;
    mark(view);
    el.innerHTML = `<p class="svopener">${sessionLink.text({id: name, name})}</p>`;   // the link that opens it, above the viewer
    el.append(view);
  };
  const states = {
    "a session mid-step": {name: "ABC-123-api-195-fix", card: `<div class="screen" data-session="x">${SCREEN}</div>`},
    "an ended session": {name: "ABC-123-api-195-review", card: `<div class="screen ended"><div class="screen-note">Ended 14:02 · last screen</div>${SCREEN}</div>`},
    "a session with no screen": {name: "ABC-123-api-195-plan", card: '<div class="screen none">No screen for this session.</div>'},
  };
  return Object.assign(part("sessionview", {draw, frame: "panel sessionview-frame", states}), {open, close, shown: () => shown});
})();
