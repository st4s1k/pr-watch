// ---------- ticketside: My tickets' side column, the opened ticket like Jira (bin/tickets/view.py's "side") ----------
// Picking a row or a subtask (ui/mytickets/, ui/ticketsubs/) shows that ticket here: its key ↗ with "Chat" (ui/sidechat/: the Ticket chat, for every ticket), "Expand" (the whole ticket in a big dialog, ui/viewdialog/: the same Ticket part
// without its head, the key link in the dialog's own; the row's ⋯ menu has Expand too; ×, Escape or the dim area close it), "My PRs" (ui/tabjump/)
// and "Stages" (ui/statemap/) at the right of that line, each only when it applies, then its title, the attributes
// (status, priority, assignee, type, sprint, points, parent), its Decisions (the story's, newest first, each with its date,
// first sentence and link; "Add a decision" under them opens its box here), its description, whole (the column scrolls
// inside), then its comments, newest last (ui/jiracomments/). Nothing opened: "Choose a ticket to see it here." The New ticket chat (ui/newticket/) takes the column, and its ×
// or End chat session gives the ticket back. Closing a row leaves the column as it is; leaving the tab empties it. The
// column is the grid's last child in the side column's place (ui/shell/), sticky and fitted to the window like the side
// chat (ui/sidechat/); under 820 px it shows only the chat. Loads with My tickets' part (dashboard/pages.py).
const ticketSide = (() => {
  const {html, render} = htmPreact;
  let chosen = "", asking = false, login = false, again = () => {}, decide = async () => ({ok: true});   // asking: false, true (a new chat) or {id, about}
  let mapFor = "";                                      // the key whose Stages opens once the column shows it (pick)
  let stamp = "", read;                                 // the tab's read words (the comments read again when they change), and the UI kit's comments read (the server's when undefined)
  const rows = new Map();                               // key => row, the subtasks included
  let wide = "";                                        // the key the dialog shows ("" when it is closed)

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

  const Hint = () => html`<div class="tshint"><p>Choose a ticket to see it here.</p><p class="muted">Click a row or a subtask.</p></div>`;

  const Description = ({doc}) => html`<div class="tsdesc"><b>Description</b><div class="cmx">${commentBody.of(doc)}</div></div>`;

  const day = at => new Date(at).toLocaleDateString("en-GB", {day: "numeric", month: "short"});

  const decisions = (r, adding) => {                    // the story's decisions, newest first, then Add a decision
    const list = r.side.decisions;
    return html`<div class="tsdecs">${list.length > 0 && html`<b>Decisions · ${list.length}</b>`}${list.map(one => html`<div class="tsdec" key=${one.id}>
      <time>${day(one.at)}</time><span>${one.says}</span>${one.link && html`<a href=${one.link} target="_blank" rel="noopener">${questionsUi.host(one.link)} ↗</a>`}</div>`)}
      <${questionsUi.AddDecision} key=${r.key} story=${r.key} onDecide=${(story, text, url) => decide(story, text, url)} adding=${adding}/></div>`;
  };

  const link = (url, text, cls = "tkey") => html`<a class=${cls} href=${url} target="_blank" rel="noopener">${text}<span class="tgo"> ↗</span></a>`;

  const prsHref = r => r.now && /^#my-prs\//.test(r.now.href || "") ? r.now.href : r.onPrs;   // the PR's card when its row links to one, else the ticket's
  const jumps = r => {
    const href = prsHref(r), steps = r.map && stateMap.link(r.key);
    return html`<div class="tsjumps"><button class="small tschat" onClick=${e => sideChat.toggle(r.key, e.currentTarget)}>Chat</button><button class="small tsexpand" onClick=${e => expand(r.key, e.currentTarget)}>Expand</button>${href && html`<a class="small tabjump" href=${href}>My PRs</a>`}${steps}</div>`;
  };

  function Ticket({r, adding = false, readComments = read, wide = false}) {   // wide: in the dialog, whose head has the key
    const s = r.side || {}, parent = s.parent, got = jiraComments.useComments(r.key, stamp, readComments);   // the UI kit's rows have none
    const attrs = [["Status", r.status && html`<i class=${"sdot " + r.tone}></i>${r.status}`],
      ["Priority", r.priority && html`<span class=${"tkprio " + r.ptone}>${r.priority}</span>`],
      ["Assignee", s.assignee], ["Type", s.type], ["Sprint", s.sprint], ["Points", s.points],
      ["Parent", parent && html`${link(parent.url, parent.key, "plink")} ${parent.title}`]].filter(([, value]) => value);
    return html`<div class="tssurface">${!wide && html`<div class="tshead">${link(r.url, r.key)}${jumps(r)}</div>`}<h3 class="tstitle">${r.title}</h3>
      <dl class="tsattrs">${attrs.map(([name, value]) => html`<div class=${name === "Parent" ? "wide" : ""} key=${name}><dt>${name}</dt><dd>${value}</dd></div>`)}</dl>
      ${Array.isArray(s.decisions) && decisions(r, adding)}
      ${s.doc && html`<${Description} key=${r.key} doc=${s.doc}/>`}
      <${jiraComments.Thread} got=${got} k=${r.key}/></div>`;
  }

  function shown() {
    if (asking && login) return html`<${newTicket.Panel} key=${asking.id || "new"} id=${asking.id} about=${asking.about} onClose=${() => ask(false)}/>`;
    const r = rows.get(chosen);
    return r ? html`<${Ticket} key=${r.key} r=${r}/>` : html`<${Hint}/>`;
  }

  function draw() {
    const el = pane();
    if (!el) return;
    render(shown(), el);
    if (sideChat.openKey() && (asking || sideChat.openKey() !== chosen)) sideChat.close();   // the chat stays only while the column shows its ticket
    const map = mapFor && rows.has(mapFor) && el.querySelector(`[data-map="${stateMap.ticketKey(mapFor)}"]`);
    mapFor = "";                                        // one draw for it, found or not
    if (map) map.click();
    el.classList.toggle("asking", !!(asking && login));
    sideChat.fitTo(el);
    drawWide();
  }

  function expand(key, from) {                          // the whole ticket in the dialog (ui/viewdialog/), the column and the chat stay behind it
    if (!rows.has(key)) return;
    const veil = viewDialog.made("ticketView", () => {
      const el = viewDialog.card('<span class="tvkey"></span>');
      el.classList.add("tview");
      return el;
    });
    viewDialog.open(veil, from, () => { wide = ""; render(null, veil.querySelector(".svscreen")); });
    wide = key;
    drawWide();
  }

  function drawWide() {                                 // the dialog's ticket, drawn again with each draw of the tab
    if (!wide) return;
    const r = rows.get(wide);
    if (!r) { viewDialog.close(); return; }             // the ticket left the tab's read
    const el = document.getElementById("ticketView").firstChild;
    el.setAttribute("aria-label", `${r.key}: ${r.title}`);
    render(link(r.url, r.key), el.querySelector(".tvkey"));
    render(html`<${Ticket} key=${r.key} r=${r} wide=${true}/>`, el.querySelector(".svscreen"));
  }

  function place(host, {groups, login: signed, again: redraw, onDecide, stamp: words, readComments}) {   // each draw of the tab: the rows to find the chosen one in
    if (host.closest(".tourex")) return;                // the tour's example rows are not the tab
    rows.clear();
    for (const group of groups) for (const r of group.rows) for (const one of [r, ...(r.subtasks || [])]) rows.set(one.key, one);
    if (!rows.has(chosen)) chosen = "";
    login = signed; again = redraw; decide = onDecide; stamp = words; read = readComments;
    made(host).hidden = false;
    draw();
  }

  function hide() {                                     // leaving the tab: nothing is kept between visits
    const el = pane();
    chosen = ""; asking = false;
    if (wide) viewDialog.close();                       // the ticket's dialog goes with the tab; a session's stays
    if (!el) return;
    el.hidden = true; render(null, el);
  }

  const choose = key => { chosen = key; draw(); again(); };
  const pick = (key, map) => { chosen = key; mapFor = map ? key : ""; };   // no draw: the tab's next draw shows it (ui/tickettab/)
  const ask = value => { asking = value; draw(); again(); };

  sideChat.follow(pane);

  // the UI kit: a ticket (with two decisions), a subtask, nothing chosen
  const para = text => ({type: "paragraph", content: [{type: "text", text}]});
  const item = text => ({type: "listItem", content: [para(text)]});
  const side = more => Object.assign({type: "Story", sprint: "Sprint 42", points: "5", assignee: "Sam Ortiz", parent: {key: "API-100",
    title: "Payments", url: "#"}, doc: {type: "doc", version: 1, content: [
    para("As a purse operator I can top up, withdraw and refund a platform purse so that its balances stay correct."),
    {type: "bulletList", content: [item("Top-up and withdrawal are idempotent per request id"), item("A refund never exceeds the amount captured"),
      item("Every change writes a ledger entry")]},
    para("Out of scope: the statement export. More text that carries on in the ticket and continues with the list of events.")]},
    decisions: []}, more);
  const decided = [{id: "d2", at: "2026-10-21T10:00:00Z", says: "A refund never exceeds the amount captured.", link: "https://example.org/thread/1"},
    {id: "d1", at: "2026-10-19T10:00:00Z", says: "The ledger entry carries the request id.", link: "https://example.org/browse/API-212"}];
  const thread = () => Promise.resolve({ok: true, rows: jiraComment.samples.map(c => ({...c, key: "API-212"}))});   // the UI kit's comments
  const row = (key, title, more) => Object.assign({key, title, url: "#", status: "In Progress", tone: "prog", priority: "= Medium",
    ptone: "medium", side: side()}, more);
  return Object.assign(part("ticketside", {kind: "card", note: "The opened ticket, like Jira.", draw: (el, {r, adding, readComments}) => render(r ? html`<${Ticket} r=${r} adding=${adding} readComments=${readComments}/>` : html`<${Hint}/>`, el),
    frame: "ticketside-frame", states: {
      "a ticket": {r: row("API-212", "Refunds: Pay back a lost parcel", {side: side({decisions: decided})}), readComments: thread},
      "Add a decision, opened": {r: row("API-212", "Refunds: Pay back a lost parcel", {side: side({decisions: decided})}), adding: true},
      "a subtask": {r: row("API-213", "Refunds: Find the lost parcels", {status: "Closed", tone: "done", side: side({type: "Sub-task", points: "3"})})},
      "nothing chosen": {},
    }}), {place, hide, choose, pick, ask, expand, chosenKey: () => chosen, asked: () => asking});
})();
