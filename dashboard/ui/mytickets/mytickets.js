// ---------- My tickets: your Jira tickets that are not done, one line each, under a heading per active sprint ----------
// A plugin's part: bin/tickets/ reads Jira and writes every word; ui/tickettab/ fetches this file the first time the
// tab opens. The band: "My tickets 12", the line under it ("from Jira at 14:41"; "Jira did not answer at 14:46", the
// last read greyed; "Connect Jira to see your tickets." with a button to Settings › Jira & references), each active
// sprint's heading and its rows, then the fold "Later · Sprint 43 and backlog · 3", closed until you open it. A row: key, title (its hover: the parent and the type), status, points, priority, what happens
// now and its one button. PR Watch's own session on it (bin/tickets/own.py): "Asks you: …" and "Plan ready · 4
// criteria" amber with Build it, "Planning · …", "Building · …" and "Draft PR #201 · private review" blue; "Stopped
// before the push: …" amber; Start or Resume on one that could not start or ended; "Waits for ABC-11's PR" dim, a
// story's other subtask. Else who is on it: "PR #194 · on My PRs", a link to its card; "Your
// session is on it", "You claimed it", "Branch ABC-123-void on origin", dim words with a hover. Else Start on a To Do
// ticket. A press waits for the server's answer (Build it tells the session first: up to two minutes) and draws the
// tab it gives; one refused says why on the row. A click elsewhere on a row opens the ticket in Jira. On a phone:
// key, title, what happens now, Start (Build it waits for the Mac or the card).
// The maintainer, 2026-10-09: "wanna new view of jira tasks asignet to me, with details from jira like sprint and
// stuff, not much, enough to fit in a line". Look: specs/mytickets-design.png (mockups/mytickets2).
const myTickets = (() => {
  const {html, render, useState} = htmPreact;
  const caret = () => html`<span class="mcar" aria-hidden="true"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor"
    stroke-width="2"><path d="M6 3.5 10.5 8 6 12.5"/></svg></span>`;
  let laterOpen = false;                                // the fold as you left it: closed at first

  const refused = {};                                  // {key: {why, until}} of a press the server refused: a minute
  let pressing = "";                                    // the key whose press waits for its answer

  const go = url => event => { if (!event.target.closest("a, button")) window.open(url, "_blank", "noopener"); };
  const tone = n => n.tone ? "pstate m-" + n.tone : "pstate m-idle" + (n.href ? "" : " dim");
  const now = n => html`<div class=${tone(n)}><div class="why"><i class="mk"></i>${
    n.href ? html`<a href=${n.href}>${n.text}</a>` : html`<span title=${n.title || undefined}>${n.text}</span>`}</div></div>`;
  const press = (key, act, onAct, redraw) => async () => {
    if (pressing) return;
    pressing = key; delete refused[key]; redraw(n => n + 1);
    const got = await onAct(key, act).catch(failure => ({ok: false, message: failure.message || "no answer"}));
    if (!got.ok) refused[key] = {why: got.message || "refused", until: Date.now() + 60e3};
    pressing = ""; redraw(n => n + 1);
  };
  const said = r => (refused[r.key] || {}).until > Date.now() ? now({tone: "you", text: refused[r.key].why})
    : r.now && now(r.now);
  const button = (r, onAct, redraw) => r.button && html`<button class=${"small" + (r.button.primary ? " primary" : "")}
    disabled=${!!pressing} onClick=${press(r.key, r.button.act, onAct, redraw)}>${pressing === r.key ? "…" : r.button.label}</button>`;
  const row = (r, points, onAct, redraw) => html`<div class="tkrow" key=${r.key} data-key=${r.key} onClick=${go(r.url)}>
    <span class="tkey">${r.key}</span>
    <a class="otitle" href=${r.url} target="_blank" rel="noopener" title=${r.hover || undefined}>${r.title}</a>
    <span class=${"tst" + (r.tone ? " " + r.tone : "")}>${r.status}</span>
    ${points && html`<span class="tm num">${r.points}</span>`}
    <span class=${"tm" + (r.high ? " high" : "")}>${r.priority}</span>
    <div class="tstate">${said(r)}${
      button(r, onAct, redraw)}</div>
  </div>`;
  const group = (g, points, onAct, redraw) => html`${g.title && html`<div class="tgroup">${g.title} <span>· ${g.note}</span></div>`}${
    g.rows.map(r => row(r, points, onAct, redraw))}`;

  // answer: GET /api/tickets; onSettings: Settings › Jira & references; onAct(key, "start" or "build"): the press,
  // its answer {ok, message} once the tab has drawn the answer it gave
  function MyTickets({answer, onSettings, onAct}) {
    const a = answer, later = a.later, [, redraw] = useState(0);
    const open = later && laterOpen;
    const flip = () => { laterOpen = !open; redraw(n => n + 1); };
    const cls = "band tickets" + (a.stale ? " stale" : "") + (a.points ? "" : " nopoints");
    return html`<section class=${cls} aria-label="My tickets">
      <h2><span class="mtitle">My tickets${a.count ? html` <span class="n">${a.count}</span>` : ""}</span></h2>
      <p class="bandnote"><span>${a.note}</span>${
        (!a.login || a.refused) && html`<button onClick=${onSettings}>Open Jira settings</button>`}</p>
      ${a.groups.map(g => group(g, a.points, onAct, redraw))}
      ${later && html`<button class="tgroup later" aria-expanded=${open ? "true" : "false"} onClick=${flip}>${caret()}Later <span>· ${
        later.note}</span></button>${open && later.rows.map(r => row(r, a.points, onAct, redraw))}`}
    </section>`;
  }

  const draw = (el, {answer, onSettings = () => {}, onAct = async () => ({ok: true})}) =>
    render(html`<${MyTickets} answer=${answer} onSettings=${onSettings} onAct=${onAct}/>`, el);

  // the gallery's states: the design's rows, a read that failed, no login, no sprint field, only Later
  const line = (key, title, status, tone, points, priority, more = {}) => Object.assign({key, title, url: "#", status, tone,
    points, priority, high: ["High", "Highest"].includes(priority), hover: "API-100: Payments · Story", now: null,
    button: null}, more);
  const pr = {kind: "pr", text: "PR #194 · on My PRs", href: "#my-prs/api/194"};
  const yours = {kind: "session", text: "Your session is on it", title: "API-205-export"};
  const branch = {kind: "branch", text: "Branch api-202-retry on origin", title: "api: api-202-retry"};
  const claimed = {kind: "claim", text: "You claimed it", title: "Claimed at 14:52 by a terminal"};
  const asks = {kind: "asks", tone: "you", text: "Asks you: which states count as void?", title: "Which states count as void?"};
  const ready = {kind: "asks", tone: "you", text: "Plan ready · 4 criteria", title: "In api · from the parent's PRs"};
  const building = {kind: "running", tone: "run", text: "Building · tests, 3 of 4 criteria", title: "In api"};
  const draft = {kind: "pr", tone: "run", text: "Draft PR #201 · private review", href: "#my-prs/api/201"};
  const ended = {kind: "stopped", tone: "you", text: "Its session ended", title: "exited with status 1"};
  const left = {kind: "stopped", tone: "you", text: "Stopped before the push: out of Sprint 42",
    title: "Its branch, worktree and plan stay"};
  const waits = {kind: "waits", tone: "", text: "Waits for API-196's PR",
    title: "PR Watch's session takes it once API-196's PR is merged or closed"};
  const start = {label: "Start", act: "start", primary: false};
  const sprint = [line("API-191", "Payments: cancel the gifts of a cancelled order", "In Progress", "prog", "8 pts", "Medium", {now: asks}),
    line("API-192", "Payments: cancel the gifts of a cancelled party", "To Do", "todo", "3 pts", "High",
      {now: ready, button: {label: "Build it", act: "build", primary: true}}),
    line("API-208", "Export: keep the file a week", "In Progress", "prog", "2 pts", "Medium", {now: left}),
    line("API-193", "Payments: archive a retry with its reason", "In Progress", "prog", "3 pts", "High", {now: building}),
    line("API-196", "Export: name the file by date", "In Review", "rev", "1 pt", "Low", {now: draft}),
    line("API-194", "Payments: count the retries that start later", "In Review", "rev", "5 pts", "High", {now: pr}),
    line("API-197", "Export: name the file by its bank", "To Do", "todo", "1 pt", "Low", {now: waits}),
    line("API-202", "Payments: retry the call after a timeout", "In Progress", "prog", "8 pts", "Medium", {now: branch}),
    line("API-203", "Payments: stop a retry that never ends", "To Do", "todo", "3 pts", "High", {now: claimed}),
    line("API-205", "Export: name the file by its date", "In Progress", "prog", "2 pts", "Medium", {now: yours}),
    line("API-207", "Export: retry when the bank times out", "In Progress", "prog", "2 pts", "Medium",
      {now: ended, button: {label: "Resume", act: "start", primary: false}}),
    line("API-198", "Export: a header line for the file", "Code Review", "", "1 pt", "Low"),
    line("API-209", "Limits: audit log for limit changes", "To Do", "todo", "5 pts", "Medium", {button: start})];
  const backlog = [line("API-210", "Audit log for price changes", "To Do", "todo", "5 pts", "Medium", {button: start})];
  const read = more => ({answer: Object.assign({login: true, note: "from Jira at 14:41", stale: false, refused: false,
    count: sprint.length + backlog.length, points: true, groups: [{title: "Sprint 42", note: `ends Wed 14 Oct · ${sprint.length}`, rows: sprint}],
    later: {note: "Sprint 43 and backlog · 1", rows: backlog}}, more)});
  return Object.assign(part("mytickets", {draw, frame: "tickets-frame", states: {
    "two groups, Later closed": read({}),
    "Jira did not answer": read({note: "Jira did not answer at 14:46", stale: true}),
    "no Jira login": read({login: false, note: "Connect Jira to see your tickets.", count: 0, groups: [], later: null}),
    "no sprint or points field": read({points: false, groups: [{title: "", note: "", rows: sprint}], later: null, count: sprint.length}),
    "only Later": read({groups: [], later: {note: "Sprint 43 and backlog · 1", rows: backlog}, count: 1}),
    "none open": read({note: "No open ticket of yours, from Jira at 14:41", count: 0, groups: [], later: null}),
  }}), {draw});
})();
