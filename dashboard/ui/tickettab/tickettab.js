// ---------- My tickets' tab: its key and address, and its part, fetched the first time the tab opens ----------
// The tab after My PRs (never in the menu-bar panel) shows your Jira tickets by sprint (bin/tickets/), with the list and its side column (ui/ticketside/): a ticket's line needs the room. Its part (ui/mytickets/) is not in the page, so the page
// stays small: the first open asks the server for its style and code (GET /api/later, dashboard/pages.py's LATER)
// and adds them, as a terminal adds xterm.js. Each open draws the kept list at once (GET /api/tickets: "as of HH:MM",
// "checking now"; only a tab that never had a read says "Reading your tickets…"), then reads Jira when its read is a
// check old (POST /api/tickets/read) and draws the list again in place; while the tab shows, the kept read again at most every minute (GET
// /api/tickets). A press posts to /api/tickets/<act> with the version of the ticket's states the page showed
// (answer.versions: Start, Build it, Send and Stop are refused when it moved since); the answer it gives is drawn,
// a refused press's too (the reload). A switch of the flow turns at
// once and goes through the page's act ("ticket-plan-on", as My PRs' switches: config.json and settings.log), then
// the tab reads its answer again (refused: the switch turns back). Each read of the tickets reads a ticket's session's
// asks for a ticket too (GET /api/newticket/needed); their buttons post to /api/newticket/needed/<open|dismiss>. The page's renderPrs calls place() on every
// draw.
// My PRs groups its PRs by ticket with the same part (ui/ticketgroups/): mineCards() draws the cards plain until the
// groups are read (GET /api/tickets/groups?keys=…: the tickets the PRs name, and each story whose session runs), then
// fetches the part when there is a group to show, and draws again; a ticket's question is answered there (ui/groupcard/ mount(); answerGroup()); the read again at most every minute, and after a press. Each group
// has the placeholder of its chat (ui/ticketchat/): mineCards() has them filled once the page set the html.
// #my-tickets/<KEY> (owns(), from the page's address; My PRs' "My tickets") opens that ticket's card, or its story's, scrolls
// it to the middle and lights it a moment (ui/cardfocus/); #my-tickets/<KEY>/map opens it and then its "Stages" once, a subtask's too, through the side column.
const ticketTab = (() => {
  const KEY = ":tickets", HASH = "#my-tickets", AGAIN = 60e3;
  let answer = null, needed = [], failed = false, askedAt = 0, asking = false, again = false, box = null, actedAt = 0;
  // My PRs' groups: the read, when, for which keys; reads in a row without a story; the jump read at once
  let tickets = null, groupsAt = 0, groupsFor = "", reading = false, missed = {}, hurried = "";
  let groupKeys = [];
  let shown = "";                                      // what the box holds: "note" or "card"
  // the key whose map the address asks for, until it is opened
  let wanted = null;
  // the key a jump asks to land on, until it is shown; {key, until}: the one lit now
  let landing = null, lit = null;

  const load = () => later("mytickets");
  // the box holds one kind of draw (Preact's card, or a note by hand): a change of kind, or a draw that threw, gets a new box
  const fresh = what => {
    if (shown === what) return;
    const next = Object.assign(document.createElement("div"), {className: "ticketsbox"});
    box.replaceWith(next); box = next; shown = what;
  };

  function draw() {
    if (!box || !box.isConnected) return;
    if (typeof myTickets === "undefined" || !answer) {
      fresh("note");
      box.innerHTML = `<div class="empty">${failed ? "My tickets did not load. It tries again in a minute." : "Reading your tickets…"}</div>`;
      return;
    }
    const target = wanted || landing, holder = target && cardOf(target);
    // the target is picked; a subtask's Stages opens from the side column
    if (holder) ticketSide.pick(target, target !== holder && target === wanted);
    fresh("card");
    try {
      myTickets.draw(box, {answer, needed, onNeeded: postNeeded, onSettings: () => openSettings("jira"), onRead: readNow, onAct: press, onFlip: flip,
        onTerm: openTerminal, local: LOCAL_PAGE, opened: holder ? [holder] : [], lit: lit && Date.now() < lit.until ? lit.key : ""});
    // half a card may be in the box: the next draw starts a new one
    } catch (e) { shown = ""; throw e; }
    const link = wanted && box.querySelector(`[data-map="${stateMap.ticketKey(wanted)}"]`);
    // one draw for it, found or not: a closed subtask with no map is not opened again
    wanted = null;
    if (link) link.click();
    if (landing) land(holder);
  }
  // a jump from My PRs: the card in the middle, lit a moment; a key not here lights nothing
  function land(holder) {
    landing = null;
    const row = holder && box.querySelector(`.tkrow[data-key="${holder}"]`);
    if (!row) return;
    // a scroll on purpose inside a redraw: the hold leaves it
    scrollHold.moved();
    row.scrollIntoView({block: "center"});
    lit = {key: holder, until: Date.now() + cardFocus.LIT_MS};
    setTimeout(draw, cardFocus.LIT_MS + 50); draw();
  }

  // the key of the row whose card holds `key`: its own, or its story's
  const cardOf = key => {
    for (const group of answer.groups) for (const r of group.rows) if (r.key === key || (r.subtasks || []).some(s => s.key === key)) return r.key;
    return null;
  };
  const owns = h => {                                   // the address h (no #) is the tab's: "my-tickets", "my-tickets/<KEY>" (lands on that card) or "my-tickets/<KEY>/map" (and opens its Steps)
    const [name, key, what] = h.split("/");
    if (name !== HASH.slice(1)) return false;
    if (what === "map") wanted = key; else if (key) landing = key;
    if (key) { box = null; hurried = ""; }                              // a new box: the tab draws afresh, with that card open
    return true;
  };

  const turned = (action, on) => {                      // the answer with that switch on or off
    answer = Object.assign({}, answer, {flow: Object.assign({}, answer.flow, {[action.replace(/^ticket-/, "")]: on})});
    actedAt = Date.now(); draw();
  };
  async function flip(action, on, control) {            // a switch of the flow: shown at once; refused, it turns back
    turned(action, on);
    const done = await act(`${action}-${on ? "on" : "off"}`, control);
    turned(action, done && done.ok ? on : !on);         // as config.json has it now: a read sent before is dropped
    void ask(false);
  }

  async function send(key, which, more, version) {     // {ok, message}, its answer drawn
    const got = await api.post(`/api/tickets/${which}`, Object.assign({key, version}, more));
    if (got.answer) { answer = got.answer; actedAt = Date.now(); draw(); }
    groupsAt = 0;
    if (got.ok && which === "unclaim" && got.message) toast(got.message);   // the give-back says what follows
    return got;
  }
  const press = (key, which, more) => send(key, which, more, ((answer || {}).versions || {})[key] || "0.0");

  const stopping = new Set();
  async function stopGroup(key) {                       // Stop on a ticket's card on My PRs: its version from the groups' read
    if (stopping.has(key)) return;                      // a second press while the first is on its way
    stopping.add(key);
    let refused = true;                                 // a Stop that worked leaves the button as it is: its card goes at once
    try {
      const got = await send(key, "stop", {}, (tickets[key] || {}).version || "0.0");
      if (got && got.ok === false) toast(got.message || "Stop failed", true);
      else { refused = false; delete tickets[key]; delete missed[key]; }   // not kept for a second read (ui/groupskeep/)
    } catch (e) { toast("Stop failed", true); }
    stopping.delete(key); groupsAt = 0; renderPrs();
    if (refused) for (const button of document.querySelectorAll("[data-tgstop]")) if (button.dataset.tgstop === key) button.disabled = false;   // the markup is the same, so the page keeps bind()'s disabled
  }

  // Send or a round's press on a ticket's question on its My PRs card: its version from the question; the card is drawn again after
  const questionVersion = key => {
    for (const ticket of Object.values(tickets)) for (const q of (ticket.card || {}).questions || []) if (q.key === key) return q.version || null;
    return null;
  };
  const answerGroup = (key, which, more) => send(key, which, more, questionVersion(key)).finally(() => renderPrs());

  const readNeeded = () => api.get("/api/newticket/needed").then(got => { if (got && Array.isArray(got.asks)) needed = got.asks; }).catch(() => {});

  async function postNeeded(what, body) {                    // a ticket's session's ask: Open a ticket…, Chat about it ("open"), Not needed ("dismiss")
    const got = await api.post(`/api/newticket/needed/${what}`, body);
    await readNeeded(); draw();
    return got;
  }

  async function readJira(sent) {                       // the tab opened: the kept list is drawn at once, "checking now", while Jira is read behind it
    const [, kept] = await Promise.all([load(), api.get("/api/tickets")]);
    if (sent > actedAt && kept && Array.isArray(kept.groups) && (kept.kept || !kept.login)) { answer = Object.assign({}, kept, {checking: true}); draw(); }   // no read ever kept: the note stays until Jira answers
    return api.post("/api/tickets/read");
  }

  async function readNow() {                            // the round arrow: Jira read at once, the read's age no matter; a press while one runs does nothing
    if (asking || !answer || answer.checking) return;
    asking = true; answer = Object.assign({}, answer, {checking: true}); draw();
    try {
      const got = await api.post("/api/tickets/read", {now: true});
      if (got && Array.isArray(got.groups)) answer = got;
    } catch (e) { /* the last answer stays */ }
    asking = false;
    if (answer.checking) answer = Object.assign({}, answer, {checking: false});
    draw();
  }

  async function ask(fresh) {                           // fresh: the tab opened, Jira read first when it is due
    if (asking) { again = true; return; }                // a read on its way: one more after it (a switch turned)
    asking = true; const sent = askedAt = Date.now();
    try {
      const [, got] = await Promise.all([load(), fresh ? readJira(sent) : api.get("/api/tickets"), readNeeded()]);
      if (!got || !Array.isArray(got.groups)) throw new Error((got && got.message) || "no answer");
      if (sent > actedAt) answer = got;                  // else a press's newer answer stays
      failed = false;
    } catch (e) {                                        // the last answer stays; none yet: says so, and asks again
      failed = !answer;
    } finally {                                          // never left set: api's 30 s limit ends a read that does not answer
      asking = false;
      if (answer && answer.checking) answer = Object.assign({}, answer, {checking: false});
    }
    draw();
    if (again) { again = false; void ask(false); }
  }

  function place(el, chosen) {                          // true when the tab is chosen: it drew into el (#prs)
    const on = chosen === KEY;
    el.closest(".grid").classList.toggle("wide", on);
    if (!on) { if (typeof ticketSide !== "undefined") ticketSide.hide(); return false; }
    const opened = !box || box.parentNode !== el;
    if (opened) { box = Object.assign(document.createElement("div"), {className: "ticketsbox"}); shown = ""; el.replaceChildren(box); }
    draw();
    if (opened || Date.now() - askedAt > AGAIN) void ask(opened);
    return true;
  }

  function readGroups(keys) {                           // the groups of those tickets, kept; drawn again when they changed
    const asked = keys.join(",");
    if (reading || (asked === groupsFor && Date.now() - groupsAt < AGAIN)) return;
    reading = true; groupsFor = asked; groupsAt = Date.now();
    api.get("/api/tickets/groups", {keys: asked}).then(got => {
      const kept = groupsKeep.next(tickets, got, missed), next = kept.tickets;   // a card once drawn stays (ui/groupskeep/)
      missed = kept.misses;
      if (!next || JSON.stringify(next) === JSON.stringify(tickets)) return;
      tickets = next;
      return (Object.keys(next).length ? load() : Promise.resolve()).then(renderPrs);
    }).catch(() => { groupsAt = 0; }).finally(() => { reading = false; });
  }

  function mineCards(shown, card) {                     // My PRs' cards, grouped by ticket once there is a group to show
    groupKeys = [...new Set(shown.map(x => x.pr.ticket).filter(Boolean))];
    if (typeof cardWanted !== "undefined" && cardWanted && cardWanted.ticket) hurry(cardWanted.ticket);   // a jump waits for a group
    readGroups(groupKeys);
    if (typeof ticketGroups === "undefined" || !tickets || !Object.keys(tickets).length) return shown.map(x => card(x)).join("");
    if (typeof ticketChat !== "undefined") queueMicrotask(() => ticketChat.mount(document));   // the page sets this html next
    queueMicrotask(() => ticketGroups.bind(document, stopGroup));
    queueMicrotask(() => groupCard.mount(document, tickets, {onAct: answerGroup}));
    return ticketGroups.html(shown, tickets, card, LOCAL_PAGE);
  }

  function hurry(key) {                                 // a jump waits for that ticket's card: the groups are read at once, once per jump
    if (hurried === key) return;
    hurried = key; groupsAt = 0; readGroups(groupKeys);
  }

  // the window shows again: the kept read is drawn, still at most once per AGAIN (place() holds it)
  document.addEventListener("visibilitychange", () => { if (!document.hidden && box && box.isConnected) renderPrs(); });

  const stale = () => { askedAt = 0; groupsAt = 0; };                 // Settings changed a switch of the flow: the next draw asks again

  return {KEY, HASH, place, stale, mineCards, owns, hurry};
})();
