// ---------- My tickets: your Jira tickets, one line each, grouped by where the work is ----------
// A plugin's part: bin/tickets/ reads Jira and writes every word; ui/tickettab/ fetches this file the first time the
// tab opens. The band: "My tickets 12 · as of 14:41", "· checking now" behind it while a check runs ("· Jira did not answer 14:46 · as
// of 14:41" amber, the last list kept), a line under it only with a button or as the answer ("Connect Jira to see your tickets." with a button to
// Settings › Jira; "No open ticket of yours, from Jira at 14:41"), with a Jira
// login the flow (ui/mineflow/'s stepper: Plan, Build, "then My PRs: Review, Fix, Push, Merge"), then the
// groups bin/tickets/view.py makes: a heading and its rows (each active sprint, "Started, outside this sprint"), or a fold,
// closed until you open it (each future and past sprint, Backlog, "Done, no sprint") or a sprint's status fold, open
// when its status is up to Settings › Tickets › "Open groups up to"; a fold you press stays so until the page reloads. A row, in two lines: the caret, the key "API-7 ↗" (the row's one link to Jira), the title
// (its hover: the parent and the type) and at the right its one button, the ⋯ menu and a move's Move and Not now; then
// the owner line, a dot in its tone (amber yours, blue while PR Watch's session works, hollow otherwise), "You:" amber
// when it waits for you or "Nothing for you now:" and the words (bin/tickets/card.py's table, one for the row and the
// card); the status, points and priority are in the side column (ui/ticketside/). A Done ticket's title is muted. A row someone else's (a story of your
// subtasks, its other subtasks) is grey and says whose it is; a row with no session of PR Watch's says "No session on
// it". Start and Resume are on a subtask's own line, never a story's (DECISIONS, 2026-11-06); a story's header shows the owner
// line of its subtask in work, with its key, and none when no subtask is open. Any click on a row but its key (Enter or Space too)
// shows the ticket in the side column (ui/ticketside/) and opens its card under it (ui/ticketcard/) when the card holds
// something (ticketCard.holds): one rounded surface with the row as its top; a story's subtasks are a part of it
// (ui/ticketsubs/), never rows under the story. A row whose card holds nothing has no chevron (its column stays) and
// a click only picks it for the side column. A move in Jira (Settings › Tickets › Jira moves): a move asked
// first is the owner line, "You: its last subtask merged. Move it to Ready to Test?", with Move and Not now; one Jira
// has no path for is the owner line too, amber: "You: Jira has no way from Pending to Ready to Test." (its hover: what
// Jira offers); a failed call says "Move to … failed: …" under the row, muted.
// PR Watch's own session on it (bin/tickets/own.py): "You: answer its question before it plans the build." and "You:
// its plan is ready, 4 criteria. Build it starts the build." amber, "Nothing for you now: it builds the change, 3 of 4
// criteria." blue while it works; while it runs the row has no button but "My PRs" (ui/tabjump/), a jump to its card there
// (#my-prs/ticket/ABC-12), where its question, plan with Build it and steps are, and "Stages" when it has a map (on a
// phone, in the ⋯ menu); the jump lights the card it lands on (ui/tickettab/), and so does a jump back from My PRs. So its
// card (ui/ticketcard/) holds only its Subtasks, and none when it has none; Start or Resume on one
// that could not start or ended; "Nothing for you now: it waits for ABC-11's PR." dim, a story's other subtask. Else
// who is on it: "PR #194 · on My PRs", a link to its card; "Your session is on it", "You claimed it", "Branch
// ABC-123-void on origin", dim words with a hover. Else Start on a To Do ticket; Start opens a dialog first
// (ui/startdialog/): "Build it, then I decide" or "Fully automatic", and a card's Flow switch changes the second
// later. A press waits for the server's answer (Build it and Send tell the session first: up to two minutes, Send's
// retry and its window up to five) and draws the tab it gives; one refused says why on the row. Send's box leaves the
// card at once: the card says your answer is sending meanwhile (ui/ticketcard/). Under the owner line, the step's grey line and
// its reminder, "Building · working · reminded 17:05" (ui/ticketstage/). On the Mac, a row's ⋯ at its right end
// (ui/ticketmenu/): Start in my session, once Settings › Tickets names your skill, opens your own session on the
// ticket and its terminal here; Open terminal opens that session again while it runs. On a phone: caret, key, title,
// the owner line, Start (Build it in the card).
// With a Jira login, "New ticket" at the right of the title opens the New ticket chat in the side column (ui/ticketside/, ui/newticket/). A ticket's
// session that says a ticket is needed shows "A ticket is needed" under its story's row (ui/ticketneeded/), whether the card
// is open or not; its two buttons open that chat, "New ticket · about <KEY>". Questions for others, what a ticket's
// session needs someone else to decide, list under the band's line (ui/questions/), before the flow.
// The maintainer, 2026-10-09: "wanna new view of jira tasks asignet to me, with details from jira like sprint and
// stuff, not much, enough to fit in a line". Look: specs/ticket-redesign-accepted.png (mockups/ticket-redesign, A5).
const myTickets = (() => {
  const {html, render, useState, useRef, useLayoutEffect} = htmPreact;
  const caret = open => html`<span class=${caretUi.cls(open)} aria-hidden="true"></span>`;   // every fold's (ui/caret/)
  const flipped = new Set();                            // the ids of the folds you pressed since the page loaded: open becomes closed and back

  const refused = {};                                  // {key: {why, until}} of a press the server refused: a minute
  const sent = {};                                      // {key: {text, asked, why}}: your answer to the question asked,
                                                        // on its way (no why) or refused: kept while its card folds
  let pressing = "";                                    // the key whose press waits for its answer
  let drawAgain = () => {};                             // draws the tab shown now: a press may outlive the one it began in

  const tone = n => n.tone ? "pstate m-" + n.tone : "pstate m-idle" + (n.href ? "" : " dim");
  // the owner line: a dot in the tone, its label ("You:", "Nothing for you now:") in the tone's colour, then the words
  const now = n => {
    const words = html`${n.label && html`<b>${n.label}</b> `}${n.text}`;
    return html`<div class=${"tkown " + tone(n)}><div class="why"><i class="mk"></i>${
      n.href ? html`<a href=${n.href} title=${n.title || undefined}>${words}</a>` : html`<span title=${n.title || undefined}>${words}</span>`}</div></div>`;
  };
  // its answer {ok, message when not}; then(): after a press that went
  const press = (key, act, onAct, more, then) => async () => {
    if (pressing) return {ok: false, message: "Another press is on its way"};
    pressing = key; delete refused[key]; drawAgain();
    const got = await onAct(key, act, more).catch(failure => ({ok: false, message: failure.message || "no answer"}));
    const why = got.ok ? "" : got.message || (act === "start" ? "Start was refused" : "refused");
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
  const markRound = onAct => (q, marks) => press(q.key, "mark", onAct, {marks})();   // Accept, Write your own, Accept all: the answer {ok}
  const sentFor = q => {                                // your answer to a card's question, if it still asks it
    const yours = sent[q.key];
    return yours && yours.asked === q.text ? yours : null;
  };
  const choose = (key, onAct) => (d, n) => press(key, "choose", onAct, {id: d.id, question: d.n, choice: n})();
  const yours = r => ({dataset: {term: r.key, ticket: r.key, mine: "1", title: `${r.key}: your session on it`},
    textContent: "Open terminal"});                     // Open terminal's button, for your session on the ticket
  // the ⋯ menu: the row's items on the Mac, Expand (the whole ticket in a dialog, ui/ticketside/: for a window that hides the side
  // column) and Stages (narrow: only where the row hides its button, ui/mytickets.css)
  const EXPAND = {label: "Expand", act: "expand"};
  const STEPS = {label: "Stages", act: "steps", narrow: true};
  const menu = (r, t) => {
    const items = [...(t.local ? r.menu || [] : []), EXPAND, ...(r.map ? [STEPS] : [])];
    return html`<${ticketMenu.TicketMenu} k=${r.key} items=${items}
      onPick=${act => act === "expand" ? ticketSide.expand(r.key, document.querySelector(`.cbmorebtn[aria-label="More for ${r.key}"]`))
        : act === "steps" ? document.querySelector(`[data-map="${stateMap.ticketKey(r.key)}"]`).click()
        : act === "term" ? t.onTerm(yours(r)) : press(r.key, act, t.onAct, undefined, () => t.onTerm(yours(r)))()}/>`;
  };
  // the row's right end, three columns that stay where they are (ui/mytickets.css): "My PRs" (a ticket whose session runs; the
  // row's own button, Move and Not now take its place), "Stages" (it has a map), the ⋯ menu
  const prsLink = r => html`<a class="small tkbtn tabjump" href=${r.onPrs}>My PRs</a>`;
  const NO_SESSION = {text: "No session on it"};
  const said = r => (refused[r.key] || {}).until > Date.now() ? now({tone: "you", label: "You:", text: refused[r.key].why})
    : r.jira && (r.jira.ask || r.jira.stuck)      // a move asked of you, or one Jira has no path for (its hover: what Jira offers)
      ? now({tone: "you", label: "You:", text: r.jira.text, title: r.jira.hover || undefined})
    : r.subtasks && !r.now ? null                 // a story has no session of its own: no subtask in work, no line
    : now(r.onPrs ? {...r.now, href: ""} : r.now || NO_SESSION);   // a ticket in progress: "My PRs" in the row's slot is its one link
  // Start (not Resume) first asks how far PR Watch goes (ui/startdialog/); the others press at once
  const asksFirst = b => b.act === "start" && b.label === "Start";
  const pressed = (r, t) => !asksFirst(r.button) ? press(r.key, r.button.act, t.onAct) : async () => {
    const chosen = await startDialog.choose({key: r.key, title: r.title, full: t.startFull});
    return chosen ? press(r.key, "start", t.onAct, {full: chosen.full})() : {ok: true};
  };
  const button = (r, t) => r.button && html`<button class=${"small tkbtn" + (r.button.primary ? " primary" : "")} title=${r.button.title || undefined}
    disabled=${!!pressing} onClick=${pressed(r, t)}>${pressing === r.key ? "…" : r.button.label}</button>`;
  // a move asked of you (bin/tickets/move.py): Move (primary) and Not now at the row's right; its question is the owner line
  // an empty For QA note instead asks "Write the note" (a link to it in Jira) and "It needs none" (the move at once)
  const asked = (r, onAct) => r.jira && r.jira.ask && r.jira.ask.note ? html`<a class="small tkbtn primary" href=${r.jira.href} target="_blank" rel="noopener">Write the note</a>
    <button class="small" disabled=${!!pressing} onClick=${press(r.key, "jiramove", onAct, {point: r.jira.ask.point, yes: true})}>It needs none</button>`
    : r.jira && r.jira.ask && html`<button class="small primary" disabled=${!!pressing}
    onClick=${press(r.key, "jiramove", onAct, {point: r.jira.ask.point, yes: true})}>Move</button>
    <button class="small" disabled=${!!pressing} onClick=${press(r.key, "jiramove", onAct, {point: r.jira.ask.point, yes: false})}>Not now</button>`;
  // a Jira call that failed, or what a story move waits for (a link to main's run when it is red), muted under the row
  // (no path is the owner line)
  const failed = r => r.jira && (r.jira.failed || r.jira.waits) && html`<div class="tkjira">${r.jira.href
    ? html`<a href=${r.jira.href} target="_blank" rel="noopener">${r.jira.text}</a>` : r.jira.text}</div>`;
  // [the row, its card under it when opened], each keyed; t: the tab's {onAct, startFull: the dialog's choice at
  // first, opened, flip, local, onTerm, lit: the key a jump landed on, lit for a moment, stamp: its read's words, so a card's comment counts read again, readComments: the
  // gallery's, the server's by default}
  const row = (r, t) => {
    const opens = ticketCard.holds(r), open = opens && t.opened.has(r.key);
    const act = opens ? () => t.flip(r.key) : () => ticketSide.choose(r.key);
    return [rowLine(r, t, opens, open, event => { if (!foldPiece.inside(event)) act(); }, foldPiece.keyed(act)), open && html`<${ticketCard.TicketCard}
      key=${r.key + ":card"} c=${r.card || null} r=${r} busy=${!!pressing} local=${t.local} onTerm=${t.onTerm} sent=${sentFor} stamp=${t.stamp}
      readComments=${t.readComments}
      onAnswer=${sendAnswer(t.onAct)} onMark=${markRound(t.onAct)} why=${q => (refused[q.key] || {}).until > Date.now() ? refused[q.key].why : ""} onChoose=${choose(r.key, t.onAct)} onPress=${r.button && pressed(r, t)}
      onSub=${s => pressed(s, t)()}
      onMove=${(s, yes) => press(s.key, "jiramove", t.onAct, {point: s.jira.ask.point, yes})()}
      onAct=${(act, more) => press(r.key, act, t.onAct, more)()}/>`,
      ...(t.needs[r.key] || []).map(t.need)];
  };
  const cls = (r, open, lit) => "tkrow" + (open ? " open" : "") + (r.theirs ? " theirs" : "")
    + (r.tone === "done" ? " done" : "") + (lit === r.key ? " lit" : "") + (ticketSide.chosenKey() === r.key ? " chosen" : "");   // a Done ticket's title muted; lit: a jump landed here
  const rowLine = (r, t, opens, open, click, keys) => html`<div class=${cls(r, open, t.lit)} key=${r.key} data-key=${r.key}
    onClick=${click} tabIndex="0" aria-expanded=${opens ? (open ? "true" : "false") : undefined} onKeyDown=${keys}>
    <span class=${"tkc" + (opens ? "" : " none")}>${caret(open)}</span>
    <a class="tkey" href=${r.url} target="_blank" rel="noopener">${r.key}<span class="tgo"> ↗</span></a>
    <div class="tkl1"><span class="otitle" title=${r.hover || undefined}>${r.title}</span>
      <div class="tkact">
        <span class="tkcol tkwork">${button(r, t)}${r.onPrs && prsLink(r)}${asked(r, t.onAct)}</span>
        <span class="tkcol tkstages">${r.map && stateMap.link(r.key)}</span><span class="tkcol tkmore">${menu(r, t)}</span></div></div>
    <div class="tkl2">${said(r)}</div>
    ${ticketStage.line(r.stage)}
    ${r.now && r.now.live && html`<div class="tklive" title=${r.now.live.title}>${r.now.live.text}</div>`}
    ${failed(r)}
  </div>`;
  const titled = g => html`${g.title} <span>· ${g.note}</span>`;
  const groupFold = (g, open, flip, rows) => html`<${foldPiece.Fold} key=${g.id} open=${open} onToggle=${flip} bar=${titled(g)}
    bodyCls="tgbody" barProps=${{class: "tgroup fold"}}>${rows}<//>`;
  // [a heading (none for the list of a read with no sprint field), then its rows] or one fold holding them, each keyed, so
  // a group that comes or goes above keeps the rows and cards below as they are
  const group = (g, t) => {
    const open = !!g.open !== flipped.has(g.id);
    if (g.fold) return [groupFold(g, open, () => t.unfold(g.id), open && g.rows.flatMap(r => row(r, t)))];
    return [g.title && html`<div class="tgroup" key=${g.id}>${titled(g)}</div>`, ...g.rows.flatMap(r => row(r, t))];
  };

  // answer: GET /api/tickets; onSettings: Settings › Jira; onAct(key, act, more): the press ("start",
  // "build", "answer" with {text}, "question" with {id, text, link}, "decision" with {text, link}, "stop", "mine"), its answer {ok, message} once the tab has drawn the answer it gave;
  // onFlip(action, on, label): a switch of the flow turned ("ticket-plan"); onTerm(button): Open terminal on a card;
  // local: the page runs on the Mac; opened: the keys whose card shows at first; lit: the key to light, or ""
  // needed: the asks of GET /api/newticket/needed; onNeeded(what, body): its post ("open" with {id, how}, "dismiss" with {id}), its answer
  function MyTickets({answer, onSettings, onAct, onFlip, onTerm, local, opened: first, needed, onNeeded, readComments, lit}) {
    const a = answer, [, redraw] = useState(0), [opened, setOpened] = useState(() => new Set(first)), ref = useRef();
    drawAgain = () => redraw(n => n + 1);
    const unfold = id => { flipped.has(id) ? flipped.delete(id) : flipped.add(id); drawAgain(); };
    useLayoutEffect(() => ticketSide.place(ref.current, {groups: a.groups, login: a.login, again: drawAgain, onDecide: (key, text, link) => onAct(key, "decision", {text, link}), stamp: a.lastRead + a.note, readComments}));   // the side column, on every draw; a layout effect: one left to the next draw would render the column inside that draw and reset its hooks
    const needs = ticketNeeded.placed(needed, a.groups);
    const need = ask => html`<${ticketNeeded.Needed} key=${"need:" + ask.id} ask=${ask} onDismiss=${() => onNeeded("dismiss", {id: ask.id})}
      onShow=${() => ticketSide.ask({id: ask.chat, about: ask.key})} onOpen=${async how => { const got = await onNeeded("open", {id: ask.id, how}); if (got && got.ok) ticketSide.ask({id: got.chat.id, about: ask.key}); }}/>`;
    const t = {needs, need, lit, stamp: a.lastRead + a.note, readComments, onAct, startFull: a.startFull, opened, local, onTerm, unfold, flip: key => { if (!opened.has(key)) ticketSide.choose(key); setOpened(was => {
      const shown = new Set(was); shown.has(key) ? shown.delete(key) : shown.add(key); return shown; }); }};
    const cls = "band tickets" + (a.stale ? " stale" : "");
    return html`<section class=${cls} aria-label="My tickets" ref=${ref}>
      <h2><span class="mtitle">My tickets${a.count ? html` <span class="n">${a.count}</span>` : ""}${
        a.lastRead && html` <span class="mtread">· ${a.lastRead}${a.checking ? " · checking now" : ""}</span>`}</span>${
        a.login && html`<${newTicket.Button} on=${ticketSide.asked()} onClick=${() => ticketSide.ask(!ticketSide.asked())}/>`}</h2>
      ${a.note && html`<p class="bandnote"><span>${a.note}</span>${
        (!a.login || a.refused) && html`<button onClick=${onSettings}>Open Jira settings</button>`}</p>`}
      ${(needs[""] || []).map(need)}
      ${a.login && html`<${questionsUi.List} questions=${a.questions || []}
        onSend=${(q, text, link) => onAct(q.key, "question", {id: q.id, text, link})}/>`}
      ${a.login && html`<div class="flowbox"><${mineFlow.Flow} ...${mineFlow.tickets(a.flow, onFlip)}/></div>`}
      ${a.groups.flatMap(g => group(g, t))}
    </section>`;
  }

  const draw = (el, {answer, onSettings = () => {}, onAct = async () => ({ok: true}), onFlip = () => {}, onTerm = () => {},
    local = false, opened = [], needed = [], onNeeded = async () => ({ok: true}), readComments, lit = ""}) => render(html`<${MyTickets} answer=${answer}
      onSettings=${onSettings} onAct=${onAct} onFlip=${onFlip} onTerm=${onTerm} local=${local} opened=${opened} needed=${needed} onNeeded=${onNeeded}
      readComments=${readComments} lit=${lit}/>`, el);

  // the gallery's states: the design's rows and every group, a story with its subtasks and one of someone else's,
  // cards opened, every status and priority colour, a read that failed, no login, no sprint field, no active sprint,
  // only Done tickets
  const priorities = {Highest: ["⇈", "highest"], High: ["↑", "high"], Medium: ["=", "medium"], Low: ["↓", ""],
    Lowest: ["⇊", ""]};                                 // view.py's PRIORITIES, for the samples
  const line = (key, title, status, tone, points, priority, more = {}) => Object.assign({key, title, url: "#", status, tone,
    points, priority: priorities[priority][0] + " " + priority, ptone: priorities[priority][1],
    hover: "API-100: Payments · Story", now: null, button: null, menu: [], jira: null}, more);
  const mine = [{label: "Start in my session", act: "mine"}], again = [{label: "Open terminal", act: "term"}];
  const pr = {kind: "pr", text: "PR #194 · on My PRs", href: "#my-prs/api/194"};
  const yourSession = {kind: "session", text: "Your session is on it", title: "API-205 · ticket-workflow"};
  const branch = {kind: "branch", text: "Branch api-202-retry on origin", title: "api: api-202-retry"};
  const claimed = {kind: "claim", text: "You claimed it", title: "Claimed at 14:52 by a terminal"};
  const YOU = "You:", NOT_YOU = "Nothing for you now:";   // bin/tickets/card.py's two labels
  const asks = {kind: "asks", tone: "you", label: YOU, text: "answer its question before it plans the build.",
    title: "Which states count as void?"};
  const ready = {kind: "asks", tone: "you", label: YOU, text: "its plan is ready, 4 criteria. Build it starts the build.",
    title: "In api · from the parent's PRs"};
  const building = {kind: "running", tone: "run", label: NOT_YOU, text: "it builds the change, 3 of 4 criteria.",
    title: "Building · tests, 3 of 4 criteria · In api"};
  const opened = {kind: "pr", tone: "", label: NOT_YOU, text: "PR #201 is open, on My PRs.", href: "#my-prs/api/201"};
  const ended = {kind: "stopped", tone: "you", label: YOU, text: "its session ended (exited with status 1). Resume goes on from its plan.",
    title: "exited with status 1"};
  const left = {kind: "stopped", tone: "you", label: YOU, text: "it stopped before the push (out of Sprint 42). Its branch, worktree and plan stay.",
    title: "Its branch, worktree and plan stay"};
  const waits = {kind: "waits", tone: "", label: NOT_YOU, text: "it waits for API-196's PR.",
    title: "PR Watch's session takes it once API-196's PR is merged or closed"};
  const planning = {kind: "running", tone: "run", label: NOT_YOU, text: "it writes the plan.", title: "Planning · writing the plan · In payments"};
  const moveAsked = {text: "its last subtask merged. Move it to Ready to Test?", ask: {point: "story"}};   // bin/tickets/move.py
  const noWay = {text: "Jira has no way from Pending to Ready to Test.", hover: "Jira offers Closed, Won't Do, Blocked from Pending.",
    stuck: true, ask: null, failed: false};   // bin/tickets/move.py: a move Jira has no path for, the owner line
  const start = {label: "Start", act: "start", primary: false};
  const cards = ticketCard.samples;
  const sprint = [line("API-191", "Payments: cancel the gifts of a cancelled order", "In Progress", "prog", "8 pts", "Medium",
    {now: asks, card: cards.asks, stage: {state: "plan", word: "Plan", text: "Plan · yours", reminded: "reminded 17:05"}}),
    line("API-192", "Payments: cancel the gifts of a cancelled party", "To Do", "todo", "3 pts", "High",
      {now: ready, button: {label: "Build it", act: "build", primary: true}, card: cards.ready}),
    line("API-208", "Export: keep the file a week", "In Progress", "prog", "2 pts", "Medium", {now: left}),
    line("API-206", "Payments: cancel a paused order", "To Do", "todo", "2 pts", "Medium",
      {now: planning, card: cards.answered}),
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
    line("API-212", "Refunds: Pay back a lost parcel", "In Progress", "prog", "8 pts", "High", {now: building,
      card: Object.assign({}, cards.building, {merged: 2}), onPrs: "#my-prs/ticket/API-212", subtasks: [
      line("API-213", "Refunds: Find the lost parcels", "Closed", "done", "3 pts", "High", {
        hover: "API-212: Refunds: Pay back a lost parcel · Sub-task"}),
      line("API-214", "Refunds: send the money back", "To Do", "todo", "3 pts", "High", {now: {kind: "waits", tone: "",
        label: NOT_YOU, text: "it waits for API-213's PR.", title: "PR Watch's session takes it once API-213's PR is merged or closed"}}),
      line("API-215", "Refunds: tell the customer", "In Progress", "prog", "2 pts", "Medium", {now: building}),
      line("API-220", "Refunds: write the audit line", "To Do", "todo", "2 pts", "Medium", {theirs: true,
        now: {kind: "theirs", tone: "", text: "Ana Lopes", title: "Not yours: PR Watch leaves it alone"}})]}),
    line("API-221", "Limits: a cap per bank", "In Review", "rev", "2 pts", "Medium", {jira: moveAsked}),
    line("API-226", "Limits: a cap per brand", "Pending", "prog", "2 pts", "Medium", {jira: noWay}),
    line("API-216", "Sizes: a cap per order", "In Progress", "prog", "", "Medium", {theirs: true,
      now: {kind: "theirs", tone: "", text: "Ana Lopes", title: "Not yours: PR Watch leaves it alone"}, button: start,
      menu: mine, subtasks: [line("API-217", "Limits: store the cap", "To Do", "todo", "2 pts", "Medium")]})];
  const payback = line("API-222", "Refunds: Pay back a lost parcel", "In Progress", "prog", "8 pts", "High", {subtasks: [   // a story with no session
    line("API-223", "Refunds: Find the lost parcels", "Closed", "done", "3 pts", "High"),
    line("API-224", "Refunds: send the money back", "In Progress", "prog", "3 pts", "High", {now: opened}),
    line("API-225", "Refunds: tell the customer", "To Do", "todo", "2 pts", "Medium", {now: {kind: "waits", tone: "",
      label: NOT_YOU, text: "it waits for API-224's PR.", title: "PR Watch's session takes it once API-224's PR is merged or closed"}})]});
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
    {id: "status:42:pending", title: "Pending", note: "1", rows: sprint.slice(0, 1), fold: true, open: true},
    {id: "status:42:closed", title: "Closed", note: "2", rows: done("API-180", "API-181"), fold: true},
    {id: "started", title: "Started, outside this sprint", note: "2", rows: started, fold: false},
    {id: "future:43", title: "Sprint 43", note: "starts Mon 19 Oct · 1", rows: future, fold: true},
    {id: "backlog", title: "Backlog", note: "3", rows: backlog, fold: true},
    {id: "past:41", title: "Sprint 41", note: "ended Mon 28 Sept · 2", rows: done("API-160", "API-161"), fold: true},
    {id: "done", title: "Done, no sprint", note: "2", rows: done("API-150", "API-151"), fold: true}];
  const quiet = () => Promise.resolve({ok: true, rows: []});   // the gallery reads no Jira: none posted
  const thread = (...keys) => () => Promise.resolve({ok: true, rows: keys.flatMap(key => jiraComment.samples.map(c => ({...c, key})))});
  const read = (more, opened = [], readComments = quiet) => ({opened, local: true, readComments, answer: Object.assign({login: true, lastRead: "read from Jira 14:41", note: "",
    stale: false, refused: false, count: sprint.length + started.length + future.length + backlog.length, points: true,
    flow: {plan: true}, groups}, more)});
  return Object.assign(part("mytickets", {kind: "card", note: "Your Jira tickets, by where the work is.", draw, frame: "tickets-frame", states: {
    "every group, the folds closed": read({}),
    "a story opened: its subtasks in its card": read({}, ["API-212"]),
    "a story with no session opened": read({count: 1, groups: [{id: "open", title: "", note: "", rows: [payback], fold: false}]},
      ["API-222"], thread("API-222", "API-224")),
    "a ticket is needed under its story's row": Object.assign(read({}), {needed: [ticketNeeded.sample({key: "API-213", story: "API-212"}).ask,
      ticketNeeded.sample({id: "cd34ef56", key: "API-193", story: "API-193", state: "chat", chat: "c1", line: "New ticket chat started · drafting from API-193's ask"}).ask]}),
    "a ticket with nothing in its card: no chevron": read({}, ["API-198"]),
    "a ticket and a story": read({count: 2, groups: [{id: "open", title: "", note: "", rows: sprint.filter(r => ["API-191", "API-212"].includes(r.key)), fold: false}]}),   // the tour's
    "a card opened: it asks you": read({}, ["API-191"]),
    "a ticket in progress: My PRs, no card": read({}, ["API-193"]),
    "cards opened: plan ready, answered, building, ended": read({}, ["API-192", "API-206", "API-193", "API-207"]),
    "every status and priority colour": read({count: 5, groups: [{id: "open", title: "", note: "", rows: colours,
      fold: false}]}),
    "Jira did not answer": read({lastRead: "Jira did not answer 14:46", stale: true}),
    "no Jira login": read({login: false, lastRead: "", note: "Connect Jira to see your tickets.", count: 0, groups: []}),
    "no sprint or points field": read({points: false, count: sprint.length,
      groups: [{id: "open", title: "", note: "", rows: sprint, fold: false},
        {id: "done", title: "Done", note: "2", rows: done("API-150", "API-151"), fold: true}]}),
    "no active sprint": read({groups: groups.slice(3), count: 2}),
    "none open": read({lastRead: "", note: "No open ticket of yours, from Jira at 14:41", count: 0, groups: groups.slice(5)}),
  }}), {draw});
})();
