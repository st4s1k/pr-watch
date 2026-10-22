// ---------- My tickets: your Jira tickets, one line each, grouped by where the work is ----------
// A plugin's part: bin/tickets/ reads Jira and writes every word; ui/tickettab/ fetches this file the first time the
// tab opens. The band: "My tickets 12", the line under it ("from Jira at 14:41"; "Jira did not answer at 14:46", the
// last read greyed; "Connect Jira to see your tickets." with a button to Settings › Jira), with a Jira
// login the flow (ui/mineflow/'s stepper: Plan, Build, "then My PRs: Review, Fix, Push, Merge"), then the
// groups bin/tickets/view.py makes: a heading and its rows (each active sprint, "Started, outside this sprint"), or a fold,
// closed until you open it and open after a reload once you did (a sprint's Done, each future and past sprint,
// Backlog, "Done, no sprint"). A row:
// key, title (its hover: the parent and the type), status (a dot, both in its kind's colour; a Done ticket's title
// muted), points, priority (Jira's arrow; red, amber, plain or grey), what happens now and its one button. A
// story's row has a caret before its title: its subtasks show under it, indented, open at first in an active sprint,
// folded elsewhere; one you open or fold stays so while the page stays loaded. A row someone else's (a story of your
// subtasks, its other subtasks) is grey and says whose it is. Start and Resume are on a story's row, never a
// subtask's. A move in Jira (Settings › Tickets › Jira moves): its words under the row, muted ("Moved to Pending"), or
// the question of one asked first, "Its last subtask merged. Move ABC-9 to Ready to Test in Jira?", Move and Not now.
// PR Watch's own session on it (bin/tickets/own.py): "Asks you: …" and "Plan ready · 4
// criteria" amber, "Planning · …", "Building · …" and "PR #201" blue, each while it runs followed by "On My PRs ›", the
// link to its card there (#my-prs/ticket/ABC-12): its question, plan with Build it, steps and Stop are on My PRs, so
// the row has no button and its short card (ui/ticketcard/) only the Fully automatic switch, the Jira comments and
// Open in Jira; "Stopped
// before the push: …" amber; Start or Resume on one that could not start or ended; "Waits for ABC-11's PR" dim, a
// story's other subtask. Else who is on it: "PR #194 · on My PRs", a link to its card; "Your
// session is on it", "You claimed it", "Branch ABC-123-void on origin", dim words with a hover. Else Start on a To Do
// ticket; Start opens a dialog first (ui/startdialog/): "Build it, then I decide" or "Fully automatic", and a card's
// "Its PRs" switch changes the second later. A press waits for the server's answer (Build it and Send tell the session first: up to two minutes, Send's
// retry and its window up to five) and draws
// the tab it gives; one refused says why on the row. Send's box leaves the card at once: the card says your answer
// is sending meanwhile (ui/ticketcard/). The key, "API-7 ↗", is the row's one link to Jira. A click elsewhere on a
// row PR Watch's session holds opens its card under it (ui/ticketcard/: each question and your answer, a choice of
// Claude Code's question dialog in its window, the steps, the repo, the criteria, Stop); on a story's row it shows
// or folds its subtasks; Enter or Space too; on a subtask's row it does nothing. On the Mac, a row's ⋯ at its right end
// (ui/ticketmenu/): Start in my session, once Settings › Tickets names your skill, opens your own session on the
// ticket and its terminal here; Open terminal opens that session again while it runs. On a phone: key, title, what
// happens now, Start (Build it in the card).
// With a Jira login, "New ticket" at the right of the title opens the New ticket chat under it (ui/newticket/). A ticket's
// session that says a ticket is needed shows "A ticket is needed" under its story's row (ui/ticketneeded/), whether the card
// is open or not; its two buttons open that chat, "New ticket · about <KEY>". Questions for others, what a ticket's
// session needs someone else to decide, list under the band's line (ui/questions/), before the flow.
// The maintainer, 2026-10-09: "wanna new view of jira tasks asignet to me, with details from jira like sprint and
// stuff, not much, enough to fit in a line". Look: specs/mytickets-design.png (mockups/mytickets2).
const myTickets = (() => {
  const {html, render, useState} = htmPreact;
  const caret = open => html`<span class=${caretUi.cls(open)} aria-hidden="true"></span>`;   // every fold's (ui/caret/)
  const unfolded = new Set();                           // the ids of the folds you opened: closed at first
  const flipped = new Set();                            // the stories you opened or folded: each the other way round
  const shows = r => !!r.open !== flipped.has(r.key);   // a story's subtasks show under it

  const refused = {};                                  // {key: {why, until}} of a press the server refused: a minute
  const sent = {};                                      // {key: {text, asked, why}}: your answer to the question asked,
                                                        // on its way (no why) or refused: kept while its card folds
  let pressing = "";                                    // the key whose press waits for its answer
  let drawAgain = () => {};                             // draws the tab shown now: a press may outlive the one it began in

  const inside = event => event.target.closest("a, button, .tkmenu");   // a press of its own: never the row's
  const tone = n => n.tone ? "pstate m-" + n.tone : "pstate m-idle" + (n.href ? "" : " dim");
  const now = n => html`<div class=${tone(n)}><div class="why"><i class="mk"></i>${
    n.href ? html`<a href=${n.href}>${n.text}</a>` : html`<span title=${n.title || undefined}>${n.text}</span>`}</div></div>`;
  // its answer {ok, message when not}; then(): after a press that went
  const press = (key, act, onAct, more, then) => async () => {
    if (pressing) return {ok: false, message: "Another press is on its way"};
    pressing = key; delete refused[key]; drawAgain();
    const got = await onAct(key, act, more).catch(failure => ({ok: false, message: failure.message || "no answer"}));
    const why = got.ok ? "" : got.message || "refused";
    if (why) refused[key] = {why, until: Date.now() + 60e3};
    pressing = ""; drawAgain();
    if (got.ok && then) then();
    return {ok: !why, message: why};
  };
  const sendAnswer = onAct => async (q, text) => {      // Send on a card, to the question of q.key: the box goes at once
    const key = q.key, asked = q.text;
    sent[key] = {text, asked};
    const got = await press(key, "answer", onAct, {text})();
    if (got.ok) delete sent[key];
    else sent[key] = {text, asked, why: got.message};
    drawAgain();
  };
  const sentFor = q => {                                // your answer to a card's question, if it still asks it
    const yours = sent[q.key];
    return yours && yours.asked === q.text ? yours : null;
  };
  const choose = (key, onAct) => (d, n) => press(key, "choose", onAct, {id: d.id, question: d.n, choice: n})();
  const yours = r => ({dataset: {term: r.key, ticket: r.key, mine: "1", title: `${r.key}: your session on it`},
    textContent: "Open terminal"});                     // Open terminal's button, for your session on the ticket
  const menu = (r, t) => t.local && r.menu && r.menu.length > 0 && html`<${ticketMenu.TicketMenu} k=${r.key} items=${r.menu}
    onPick=${act => act === "term" ? t.onTerm(yours(r)) : press(r.key, act, t.onAct, undefined, () => t.onTerm(yours(r)))()}/>`;
  const said = r => (refused[r.key] || {}).until > Date.now() ? now({tone: "you", text: refused[r.key].why})
    : r.now && now(r.onPrs ? {...r.now, href: ""} : r.now);   // a ticket in progress: "On My PRs ›" is its one link there
  const onPrs = r => r.onPrs && html`<a class="tkonprs" href=${r.onPrs}>On My PRs ›</a>`;
  // Start (not Resume) first asks how far PR Watch goes (ui/startdialog/); the others press at once
  const asksFirst = b => b.act === "start" && b.label === "Start";
  const pressed = (r, t) => !asksFirst(r.button) ? press(r.key, r.button.act, t.onAct) : async () => {
    const chosen = await startDialog.choose({key: r.key, title: r.title, full: t.startFull});
    return chosen ? press(r.key, "start", t.onAct, {full: chosen.full})() : {ok: true};
  };
  const button = (r, t) => r.button && html`<button class=${"small" + (r.button.primary ? " primary" : "")}
    disabled=${!!pressing} onClick=${pressed(r, t)}>${pressing === r.key ? "…" : r.button.label}</button>`;
  // what its Jira moves say (bin/tickets/move.py): the words, muted; a move asked, its question and Move (primary), Not now
  const jiraLine = (r, onAct) => r.jira && html`<div class=${"tkjira" + (r.jira.ask ? " ask" : "")}>${r.jira.text}${r.jira.ask && html`
    <button class="small primary" disabled=${!!pressing} onClick=${press(r.key, "jiramove", onAct, {point: r.jira.ask.point, yes: true})}>Move</button>
    <button class="small" disabled=${!!pressing} onClick=${press(r.key, "jiramove", onAct, {point: r.jira.ask.point, yes: false})}>Not now</button>`}</div>`;
  const keyed = flip => event => {                     // Enter or Space on a row that flips: as a click
    if ((event.key === "Enter" || event.key === " ") && event.target === event.currentTarget) { event.preventDefault(); flip(); }
  };
  // [the row, its card under it when opened, a story's subtasks while they show], each keyed; t: the tab's {points,
  // onAct, startFull: the dialog's choice at first, opened, flip, local, onTerm, flipStory, stamp: its read's note, so a card's Jira comments read again}; sub: a story's subtask
  const row = (r, t, sub) => {
    const open = !!r.card && t.opened.has(r.key);
    const flip = r.card ? () => t.flip(r.key) : r.subtasks ? () => t.flipStory(r.key) : null;   // its card, else its subtasks
    const click = flip && (event => { if (!inside(event)) flip(); });
    return [rowLine(r, t, open, click, flip && keyed(flip), sub), open && html`<${ticketCard.TicketCard} key=${r.key + ":card"}
      c=${r.card} r=${r} busy=${!!pressing} local=${t.local} onTerm=${t.onTerm} sent=${sentFor} stamp=${t.stamp}
      onAnswer=${sendAnswer(t.onAct)} onChoose=${choose(r.key, t.onAct)}
      onAct=${(act, more) => press(r.key, act, t.onAct, more)()}/>`,
      ...(t.needs[r.key] || []).map(t.need),
      ...(r.subtasks && shows(r) ? r.subtasks.flatMap(s => row(s, t, true)) : [])];
  };
  const fold = (r, t) => r.subtasks && html`<button class="tcar" aria-expanded=${shows(r) ? "true" : "false"}
    aria-label=${`${shows(r) ? "Fold" : "Show"} the subtasks of ${r.key}`} onClick=${() => t.flipStory(r.key)}>${caret(shows(r))}</button>`;
  const cls = (r, open, sub) => "tkrow" + (open ? " open" : "") + (sub ? " sub" : "") + (r.theirs ? " theirs" : "")
    + (r.tone === "done" ? " done" : "");             // a Done ticket's title muted
  const rowLine = (r, t, open, click, keys, sub) => html`<div class=${cls(r, open, sub)} key=${r.key} data-key=${r.key}
    onClick=${click || undefined} tabIndex=${keys ? 0 : undefined} onKeyDown=${keys || undefined}>
    <a class="tkey" href=${r.url} target="_blank" rel="noopener">${r.key}<span class="tgo"> ↗</span></a>
    <span class="ttl">${fold(r, t)}<span class="otitle" title=${r.hover || undefined}>${r.title}</span></span>
    <span class=${"tst" + (r.tone ? " " + r.tone : "")}>${r.status}</span>
    ${t.points && html`<span class="tm num">${r.points}</span>`}
    <span class=${"tm" + (r.ptone ? " " + r.ptone : "")}>${r.priority}</span>
    <div class="tstate">${said(r)}${onPrs(r)}${button(r, t)}${menu(r, t)}</div>
    ${r.now && r.now.live && html`<div class="tklive" title=${r.now.live.title}>${r.now.live.text}</div>`}
    ${jiraLine(r, t.onAct)}
  </div>`;
  const titled = g => html`${g.title} <span>· ${g.note}</span>`;
  const groupFold = (g, open, flip) => html`<button class="tgroup fold" key=${g.id} aria-expanded=${open ? "true" : "false"}
    onClick=${flip}>${caret(open)}${titled(g)}</button>`;
  // [a heading (none for the list of a read with no sprint field) or a fold, then its rows while open], each keyed, so
  // a group that comes or goes above keeps the rows and cards below as they are
  const group = (g, t) => {
    const open = !g.fold || unfolded.has(g.id);
    const top = g.fold ? groupFold(g, open, () => t.unfold(g.id)) : g.title && html`<div class="tgroup" key=${g.id}>${titled(g)}</div>`;
    return [top, ...(open ? g.rows.flatMap(r => row(r, t)) : [])];
  };

  // answer: GET /api/tickets; onSettings: Settings › Jira; onAct(key, act, more): the press ("start",
  // "build", "answer" with {text}, "question" with {id, text, link}, "decision" with {text, link}, "stop", "mine"), its answer {ok, message} once the tab has drawn the answer it gave;
  // onFlip(action, on, label): a switch of the flow turned ("ticket-plan"); onTerm(button): Open terminal on a card;
  // local: the page runs on the Mac; opened: the keys whose card shows at first
  // needed: the asks of GET /api/newticket/needed; onNeeded(what, body): its post ("open" with {id, how}, "dismiss" with {id}), its answer
  function MyTickets({answer, onSettings, onAct, onFlip, onTerm, local, opened: first, needed, onNeeded}) {
    const a = answer, [, redraw] = useState(0), [opened, setOpened] = useState(() => new Set(first)), [asking, setAsking] = useState(false);
    drawAgain = () => redraw(n => n + 1);
    const unfold = id => { unfolded.has(id) ? unfolded.delete(id) : unfolded.add(id); drawAgain(); };
    const flipStory = key => { flipped.has(key) ? flipped.delete(key) : flipped.add(key); drawAgain(); };
    const needs = ticketNeeded.placed(needed, a.groups);                         // asking: false, true (a new chat) or {id, about}
    const need = ask => html`<${ticketNeeded.Needed} key=${"need:" + ask.id} ask=${ask} onDismiss=${() => onNeeded("dismiss", {id: ask.id})}
      onShow=${() => setAsking({id: ask.chat, about: ask.key})} onOpen=${async how => { const got = await onNeeded("open", {id: ask.id, how}); if (got && got.ok) setAsking({id: got.chat.id, about: ask.key}); }}/>`;
    const t = {needs, need, points: a.points, stamp: a.note, onAct, startFull: a.startFull, opened, local, onTerm, unfold, flipStory, flip: key => setOpened(was => {
      const shown = new Set(was); shown.has(key) ? shown.delete(key) : shown.add(key); return shown; })};
    const cls = "band tickets" + (a.stale ? " stale" : "") + (a.points ? "" : " nopoints");
    return html`<section class=${cls} aria-label="My tickets">
      <h2><span class="mtitle">My tickets${a.count ? html` <span class="n">${a.count}</span>` : ""}</span>${
        a.login && html`<${newTicket.Button} on=${asking} onClick=${() => setAsking(!asking)}/>`}</h2>
      ${a.login && asking && html`<${newTicket.Panel} key=${asking.id || "new"} id=${asking.id} about=${asking.about}
        onClose=${() => setAsking(false)}/>`}
      <p class="bandnote"><span>${a.note}</span>${
        (!a.login || a.refused) && html`<button onClick=${onSettings}>Open Jira settings</button>`}</p>
      ${(needs[""] || []).map(need)}
      ${a.login && html`<${questionsUi.List} questions=${a.questions || []}
        onSend=${(q, text, link) => onAct(q.key, "question", {id: q.id, text, link})}
        onDecide=${(key, text, link) => onAct(key, "decision", {text, link})}/>`}
      ${a.login && html`<div class="flowbox"><${mineFlow.Flow} ...${mineFlow.tickets(a.flow, onFlip)}/></div>`}
      ${a.groups.flatMap(g => group(g, t))}
    </section>`;
  }

  const draw = (el, {answer, onSettings = () => {}, onAct = async () => ({ok: true}), onFlip = () => {}, onTerm = () => {},
    local = false, opened = [], needed = [], onNeeded = async () => ({ok: true})}) => render(html`<${MyTickets} answer=${answer}
      onSettings=${onSettings} onAct=${onAct} onFlip=${onFlip} onTerm=${onTerm} local=${local} opened=${opened} needed=${needed} onNeeded=${onNeeded}/>`, el);

  // the gallery's states: the design's rows and every group, a story with its subtasks and one of someone else's,
  // cards opened, every status and priority colour, a read that failed, no login, no sprint field, no active sprint,
  // only Done tickets
  const priorities = {Highest: ["⇈", "highest"], High: ["↑", "high"], Medium: ["=", "medium"], Low: ["↓", ""],
    Lowest: ["⇊", ""]};                                 // view.py's PRIORITIES, for the samples
  const line = (key, title, status, tone, points, priority, more = {}) => Object.assign({key, title, url: "#", status, tone,
    points, priority: priorities[priority][0] + " " + priority, ptone: priorities[priority][1],
    hover: "API-100: Payments · Story", now: null, button: null, menu: []}, more);
  const mine = [{label: "Start in my session", act: "mine"}], again = [{label: "Open terminal", act: "term"}];
  const pr = {kind: "pr", text: "PR #194 · on My PRs", href: "#my-prs/api/194"};
  const yourSession = {kind: "session", text: "Your session is on it", title: "API-205 · ticket-workflow"};
  const branch = {kind: "branch", text: "Branch api-202-retry on origin", title: "api: api-202-retry"};
  const claimed = {kind: "claim", text: "You claimed it", title: "Claimed at 14:52 by a terminal"};
  const asks = {kind: "asks", tone: "you", text: "Asks you: which states count as void?", title: "Which states count as void?"};
  const ready = {kind: "asks", tone: "you", text: "Plan ready · 4 criteria", title: "In api · from the parent's PRs"};
  const building = {kind: "running", tone: "run", text: "Building · tests, 3 of 4 criteria", title: "In api"};
  const opened = {kind: "pr", tone: "run", text: "PR #201 · on My PRs", href: "#my-prs/api/201"};
  const ended = {kind: "stopped", tone: "you", text: "Its session ended", title: "exited with status 1"};
  const left = {kind: "stopped", tone: "you", text: "Stopped before the push: out of Sprint 42",
    title: "Its branch, worktree and plan stay"};
  const waits = {kind: "waits", tone: "", text: "Waits for API-196's PR",
    title: "PR Watch's session takes it once API-196's PR is merged or closed"};
  const start = {label: "Start", act: "start", primary: false};
  const cards = ticketCard.samples;
  const sprint = [line("API-191", "Payments: cancel the gifts of a cancelled order", "In Progress", "prog", "8 pts", "Medium",
    {now: asks, card: cards.asks}),
    line("API-192", "Payments: cancel the gifts of a cancelled party", "To Do", "todo", "3 pts", "High",
      {now: ready, button: {label: "Build it", act: "build", primary: true}, card: cards.ready}),
    line("API-208", "Export: keep the file a week", "In Progress", "prog", "2 pts", "Medium", {now: left}),
    line("API-206", "Payments: cancel a paused order", "To Do", "todo", "2 pts", "Medium",
      {now: {kind: "running", tone: "run", text: "Planning · writing the plan", title: "In payments"}, card: cards.answered}),
    line("API-193", "Payments: archive a retry with its reason", "In Progress", "prog", "3 pts", "High",
      {now: building, card: cards.building, onPrs: "#my-prs/ticket/API-193"}),
    line("API-196", "Export: name the file by date", "In Review", "rev", "1 pt", "Low", {now: opened}),
    line("API-194", "Payments: count the retries that start later", "In Review", "rev", "5 pts", "High", {now: pr}),
    line("API-197", "Export: name the file by its bank", "To Do", "todo", "1 pt", "Low", {now: waits}),
    line("API-202", "Payments: retry the call after a timeout", "In Progress", "prog", "8 pts", "Medium", {now: branch}),
    line("API-203", "Payments: stop a retry that never ends", "To Do", "todo", "3 pts", "High", {now: claimed}),
    line("API-205", "Export: name the file by its date", "In Progress", "prog", "2 pts", "Medium", {now: yourSession, menu: again}),
    line("API-207", "Export: retry when the bank times out", "In Progress", "prog", "2 pts", "Medium",
      {now: ended, button: {label: "Resume", act: "start", primary: false}, card: cards.ended}),
    line("API-198", "Export: a header line for the file", "Code Review", "rev", "1 pt", "Low"),
    line("API-209", "Limits: audit log for limit changes", "To Do", "todo", "5 pts", "Medium", {button: start, menu: mine}),
    line("API-212", "Refunds: Pay back a lost parcel", "In Progress", "prog", "8 pts", "High", {open: true, subtasks: [
      line("API-213", "Refunds: Find the lost parcels", "In Progress", "prog", "3 pts", "High", {now: building,
        hover: "API-212: Refunds: Pay back a lost parcel · Sub-task"}),
      line("API-214", "Refunds: send the money back", "To Do", "todo", "3 pts", "High", {now: {kind: "waits", tone: "",
        text: "Waits for API-213's PR", title: "PR Watch's session takes it once API-213's PR is merged or closed"}}),
      line("API-215", "Refunds: tell the customer", "To Do", "todo", "2 pts", "Medium", {theirs: true,
        now: {kind: "theirs", tone: "", text: "Ana Lopes", title: "Not yours: PR Watch leaves it alone"}})]}),
    line("API-216", "Sizes: a cap per order", "In Progress", "prog", "", "Medium", {theirs: true, open: true,
      now: {kind: "theirs", tone: "", text: "Ana Lopes", title: "Not yours: PR Watch leaves it alone"}, button: start,
      menu: mine, subtasks: [line("API-217", "Limits: store the cap", "To Do", "todo", "2 pts", "Medium")]})];
  const backlog = [line("API-210", "Audit log for price changes", "To Do", "todo", "5 pts", "Medium", {button: start, menu: mine}),
    line("API-218", "Export: a file per week", "To Do", "todo", "5 pts", "Medium", {button: start, menu: mine, subtasks: [
      line("API-219", "Export: name the weekly file", "To Do", "todo", "2 pts", "Medium")]})];
  const started = [line("API-170", "Limits: a cap per customer", "In Progress", "prog", "3 pts", "Medium"),
    line("API-171", "Export: a file per bank", "To Do", "todo", "2 pts", "Low", {now: yourSession, menu: again})];
  const future = [line("API-211", "Limits: a cap per day", "To Do", "todo", "3 pts", "Medium", {button: start, menu: mine})];
  const done = (...keys) => keys.map((key, at) => line(key, ["Payments: void a settled gift", "Export: a file per day"][at % 2],
    "Done", "done", at % 2 ? "1 pt" : "3 pts", at % 2 ? "Low" : "Medium"));
  const colours = [line("API-101", "Settle a void gift", "To Do", "todo", "3 pts", "Highest"),   // mockups/ticket-colors
    line("API-102", "Gift card limits", "In Progress", "prog", "5 pts", "High"),
    line("API-103", "Seed gift controls", "In Review", "rev", "2 pts", "Medium"),
    line("API-104", "Outbox retries", "Blocked", "block", "3 pts", "Medium"),
    line("API-105", "Shop opening", "Verified on Dev", "prog", "1 pt", "Low"),
    line("API-106", "Error codes", "Closed", "done", "2 pts", "Lowest")];
  const groups = [{id: "active:42", title: "Sprint 42", note: `ends Wed 14 Oct · ${sprint.length}`, rows: sprint, fold: false},
    {id: "done:42", title: "Done", note: "2", rows: done("API-180", "API-181"), fold: true},
    {id: "started", title: "Started, outside this sprint", note: "2", rows: started, fold: false},
    {id: "future:43", title: "Sprint 43", note: "starts Mon 19 Oct · 1", rows: future, fold: true},
    {id: "backlog", title: "Backlog", note: "3", rows: backlog, fold: true},
    {id: "past:41", title: "Sprint 41", note: "ended Mon 28 Sept · 2", rows: done("API-160", "API-161"), fold: true},
    {id: "done", title: "Done, no sprint", note: "2", rows: done("API-150", "API-151"), fold: true}];
  const read = (more, opened = []) => ({opened, local: true, answer: Object.assign({login: true, note: "from Jira at 14:41",
    stale: false, refused: false, count: sprint.length + started.length + future.length + backlog.length, points: true,
    flow: {plan: true}, groups}, more)});
  return Object.assign(part("mytickets", {draw, frame: "tickets-frame", states: {
    "every group, the folds closed": read({}),
    "a story's subtasks under it, one story folded": read({groups: [groups[0], Object.assign({}, groups[4], {fold: false})]}),
    "a ticket is needed under its story's row": Object.assign(read({}), {needed: [ticketNeeded.sample({key: "API-213", story: "API-212"}).ask,
      ticketNeeded.sample({id: "cd34ef56", key: "API-193", story: "API-193", state: "chat", chat: "c1", line: "New ticket chat started · drafting from API-193's ask"}).ask]}),
    "a card opened: it asks you": read({}, ["API-191"]),
    "a ticket in progress: On My PRs and its short card": read({}, ["API-193"]),
    "cards opened: plan ready, answered, building, ended": read({}, ["API-192", "API-206", "API-193", "API-207"]),
    "every status and priority colour": read({count: 5, groups: [{id: "open", title: "", note: "", rows: colours,
      fold: false}]}),
    "Jira did not answer": read({note: "Jira did not answer at 14:46", stale: true}),
    "no Jira login": read({login: false, note: "Connect Jira to see your tickets.", count: 0, groups: []}),
    "no sprint or points field": read({points: false, count: sprint.length,
      groups: [{id: "open", title: "", note: "", rows: sprint, fold: false},
        {id: "done", title: "Done", note: "2", rows: done("API-150", "API-151"), fold: true}]}),
    "no active sprint": read({groups: groups.slice(3), count: 2}),
    "none open": read({note: "No open ticket of yours, from Jira at 14:41", count: 0, groups: groups.slice(5)}),
  }}), {draw});
})();
