// ---------- ticketside: My tickets' side column, the opened ticket like Jira (bin/tickets/view.py's "side") ----------
// Opening a row or a subtask (ui/mytickets/, ui/ticketsubs/) shows that ticket here: its key ↗, title, the attributes
// (status, priority, assignee, type, sprint, points, parent), its Decisions (the story's, newest first, each with its date,
// first sentence and link; "Add a decision" under them opens its box here) and its description, clamped to about six lines with "Show
// all". Nothing opened: "Choose a ticket to see it here." The New ticket chat (ui/newticket/) takes the column, and its ×
// or End chat session gives the ticket back. Closing a row leaves the column as it is; leaving the tab empties it. The
// column is the grid's last child in the side column's place (ui/shell/), sticky and fitted to the window like the side
// chat (ui/sidechat/); under 820 px it shows only the chat. Loads with My tickets' part (dashboard/pages.py).
const ticketSide = (() => {
  const {html, render, useState, useRef, useLayoutEffect} = htmPreact;
  let chosen = "", asking = false, login = false, again = () => {}, decide = async () => ({ok: true});   // asking: false, true (a new chat) or {id, about}
  const rows = new Map();                               // key => row, the subtasks included

  const pane = () => document.getElementById("ticketSide");

  function made(host) {                                 // the column, made once, the grid's last child (else right after host)
    let el = pane();
    if (el) return el;
    el = document.createElement("aside");
    el.className = "ticketside"; el.id = "ticketSide"; el.setAttribute("aria-label", "Ticket");
    const grid = host.closest(".grid");
    if (grid) grid.appendChild(el); else host.after(el);
    return el;
  }

  const Hint = () => html`<div class="tshint"><p>Choose a ticket to see it here.</p><p class="muted">Open a row or a subtask.</p></div>`;

  function Description({doc}) {                         // clamped; "Show all" only when the clamp cuts something
    const box = useRef(), [all, setAll] = useState(false), [long, setLong] = useState(false);
    useLayoutEffect(() => {                             // measured again when the box changes size: a wider column, a late font
      const el = box.current, measure = () => setLong(el.scrollHeight > el.clientHeight);
      if (all) return;
      measure();
      const watch = new ResizeObserver(measure);
      watch.observe(el);
      return () => watch.disconnect();
    }, [all, doc]);
    return html`<div class="tsdesc"><b>Description</b><div class=${"cmx" + (all ? "" : " long")} ref=${box}>${commentBody.of(doc)}</div>${
      long && !all && html`<button class="linkbtn cmall" onClick=${() => setAll(true)}>Show all</button>`}</div>`;
  }

  const day = at => new Date(at).toLocaleDateString("en-GB", {day: "numeric", month: "short"});

  function Decisions({r, adding}) {                     // the story's decisions, newest first, then Add a decision
    const list = r.side.decisions;
    return html`<div class="tsdecs">${list.length > 0 && html`<b>Decisions · ${list.length}</b>`}${list.map(one => html`<div class="tsdec" key=${one.id}>
      <time>${day(one.at)}</time><span>${one.says}</span><a href=${one.link} target="_blank" rel="noopener">${questionsUi.host(one.link)} ↗</a></div>`)}
      <${questionsUi.AddDecision} key=${r.key} story=${r.key} onDecide=${(story, text, url) => decide(story, text, url)} adding=${adding}/></div>`;
  }

  const link = (url, text, cls = "tkey") => html`<a class=${cls} href=${url} target="_blank" rel="noopener">${text}<span class="tgo"> ↗</span></a>`;

  function Ticket({r, adding = false}) {
    const s = r.side || {}, parent = s.parent;   // the gallery's rows have none
    const attrs = [["Status", r.status && html`<i class=${"sdot " + r.tone}></i>${r.status}`],
      ["Priority", r.priority && html`<span class=${"tkprio " + r.ptone}>${r.priority}</span>`],
      ["Assignee", s.assignee], ["Type", s.type], ["Sprint", s.sprint], ["Points", s.points],
      ["Parent", parent && html`${link(parent.url, parent.key, "plink")} ${parent.title}`]].filter(([, value]) => value);
    return html`<div class="tssurface"><div class="tshead">${link(r.url, r.key)}</div><h3 class="tstitle">${r.title}</h3>
      <dl class="tsattrs">${attrs.map(([name, value]) => html`<div class=${name === "Parent" ? "wide" : ""} key=${name}><dt>${name}</dt><dd>${value}</dd></div>`)}</dl>
      ${Array.isArray(s.decisions) && html`<${Decisions} r=${r} adding=${adding}/>`}
      ${s.doc && html`<${Description} key=${r.key} doc=${s.doc}/>`}</div>`;
  }

  function Side() {
    if (asking && login) return html`<${newTicket.Panel} key=${asking.id || "new"} id=${asking.id} about=${asking.about} onClose=${() => ask(false)}/>`;
    const r = rows.get(chosen);
    return r ? html`<${Ticket} r=${r}/>` : html`<${Hint}/>`;
  }

  function draw() {
    const el = pane();
    if (!el) return;
    render(html`<${Side}/>`, el);
    el.classList.toggle("asking", !!(asking && login));
    sideChat.fitTo(el);
  }

  function place(host, {groups, login: signed, again: redraw, onDecide}) {   // each draw of the tab: the rows to find the chosen one in
    if (host.closest(".tourex")) return;                // the tour's example rows are not the tab
    rows.clear();
    for (const group of groups) for (const r of group.rows) for (const one of [r, ...(r.subtasks || [])]) rows.set(one.key, one);
    if (!rows.has(chosen)) chosen = "";
    login = signed; again = redraw; decide = onDecide;
    made(host).hidden = false;
    draw();
  }

  function hide() {                                     // leaving the tab: nothing is kept between visits
    const el = pane();
    chosen = ""; asking = false;
    if (!el) return;
    el.hidden = true; render(null, el);
  }

  const choose = key => { chosen = key; draw(); again(); };
  const ask = value => { asking = value; draw(); again(); };

  window.addEventListener("scroll", () => sideChat.fitTo(pane()), {passive: true});
  window.addEventListener("resize", () => sideChat.fitTo(pane()));

  // the gallery: a ticket (with two decisions), a subtask, nothing chosen
  const para = text => ({type: "paragraph", content: [{type: "text", text}]});
  const item = text => ({type: "listItem", content: [para(text)]});
  const side = more => Object.assign({type: "Story", sprint: "Sprint 42", points: "5", assignee: "You", parent: {key: "API-100",
    title: "Payments", url: "#"}, doc: {type: "doc", version: 1, content: [
    para("As a purse operator I can top up, withdraw and refund a platform purse so that its balances stay correct."),
    {type: "bulletList", content: [item("Top-up and withdrawal are idempotent per request id"), item("A refund never exceeds the amount captured"),
      item("Every change writes a ledger entry")]},
    para("Out of scope: the statement export. More text that carries on in the ticket and continues with the list of events.")]},
    decisions: []}, more);
  const decided = [{id: "d2", at: "2026-10-21T10:00:00Z", says: "A refund never exceeds the amount captured.", link: "https://example.org/thread/1"},
    {id: "d1", at: "2026-10-19T10:00:00Z", says: "The ledger entry carries the request id.", link: "https://example.org/browse/API-212"}];
  const row = (key, title, more) => Object.assign({key, title, url: "#", status: "In Progress", tone: "prog", priority: "= Medium",
    ptone: "medium", side: side()}, more);
  return Object.assign(part("ticketside", {draw: (el, {r, adding}) => render(r ? html`<${Ticket} r=${r} adding=${adding}/>` : html`<${Hint}/>`, el),
    frame: "ticketside-frame", states: {
      "a ticket": {r: row("API-212", "Refunds: Pay back a lost parcel", {side: side({decisions: decided})})},
      "Add a decision, opened": {r: row("API-212", "Refunds: Pay back a lost parcel", {side: side({decisions: decided})}), adding: true},
      "a subtask": {r: row("API-213", "Refunds: Find the lost parcels", {status: "Closed", tone: "done", side: side({type: "Sub-task", points: "3"})})},
      "nothing chosen": {},
    }}), {place, hide, choose, ask, chosenKey: () => chosen, asked: () => asking});
})();
