// ---------- Sessions: every Claude session PR Watch started, live or ended, and any rogue one ----------
// GET /api/sessions (dashboard/sessionsheet.py), one page of rows, live first. A row's Open terminal, Stop or End
// session and Export are the page's own buttons (data-term, data-bg, data-export: the page binds them as on a card);
// End it on a red row is this part's. The sheet sits beside Activity, opens from its Sessions link (and #sessions)
// and reads again every few seconds while it is open; the link and the panel's Sessions row show the count (the
// status's "sessions" slice: the live ones, red with the rogue ones the last check found).
const sessionSheet = (() => {
  const {html, render} = htmPreact;
  const EVERY = 5000;                                   // a read while the sheet is open
  const STATE = {                                       // a row's state now, in words
    running: () => "running",
    open: (row, when) => "idle, open " + (row.owes ? "until it answers your session" : "for questions" + (row.until ? ` until ${when(row.until)}` : "")),
    ended: (row, when) => "ended" + (row.endedAt ? ` ${when(row.endedAt)}` : "") + (row.why ? `: ${row.why}` : ""),
  };
  const UNITS = 1e6;
  const units = n => n == null ? "" : `${n >= 10 * UNITS ? Math.round(n / UNITS) : (n / UNITS).toFixed(1)} M units`;
  const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
  const tone = row => row.rogue ? "red" : row.own || row.state === "ended" ? "grey" : row.state === "running" ? "blue" : "green";

  function name(row) {                                  // its PR, its job, its head; a window or a process without one
    if (row.own) return [row.own, row.tmux ? `tmux ${row.tmux}` : `process ${row.pid}`].join(" · ");
    const ticket = !row.rogue && row.key && [row.repo, row.key.split("@")[0]].filter(Boolean).join(" ");   // a plan or build session: no PR yet
    const where = row.repo && row.pr ? `${row.repo} #${row.pr}` : ticket || (row.tmux ? `tmux ${row.tmux}` : `process ${row.pid}`);
    return [where, row.job, row.head && row.head.slice(0, 7)].filter(Boolean).join(" · ");
  }
  function facts(row, when) {                           // what it is now, when it started, what it did and used
    return [row.rogue && `rogue: ${row.rogue}`, row.rogue && row.repo && row.tmux && `tmux ${row.tmux}`,
      !row.own && (!row.rogue || row.rogue !== row.why) && STATE[row.state](row, when), row.startedAt && `${row.own || row.rogue ? "since" : "started"} ${when(row.startedAt)}`,
      row.model, row.actions != null && plural(row.actions, "action"), units(row.units)].filter(Boolean).join(" · ");
  }
  function actions(row, local, onEndIt) {              // the ones that apply to it
    const key = row.pr ? `${row.repo}#${row.pr}` : row.id, can = row.can || {};   // each button names its own session: the row's id
    return html`<span class="sacts">
      ${local && can.term && html`<button class="linkbtn" data-term=${key} data-session=${row.id} data-title=${row.pr ? undefined : name(row)} data-dev=${row.dev ? "1" : undefined} title="Its window in a terminal here: type into it; Close leaves it running">Open terminal</button>`}
      ${can.end === "review-stop" && html`<button class="linkbtn" data-bg=${key} data-bg-act="review-stop" data-mine=${row.mine ? "" : undefined} title="Ends its pass now: asks first">Stop</button>`}
      ${can.end === "review-close" && html`<button class="linkbtn" data-bg=${key} data-bg-act="review-close" title="The review is done; this ends its session early. Nothing changes on GitHub.">End session</button>`}
      ${local && can.export && html`<button class="linkbtn" data-export=${key} data-session=${row.id} title="Save this session's whole history as one Markdown file, shown in Finder">Export</button>`}
      ${can.endIt && html`<button class="danger" onClick=${() => onEndIt(row)} title="Closes its window, or stops its process, now">End it</button>`}
    </span>`;
  }

  function Sessions({rows, page, pages, live, rogue, when, local = true, onPage = () => {}, onEndIt = () => {}}) {
    if (!rows.length) return html`<div class="errempty">No session yet. Each review PR Watch starts shows here, live or ended, as long as the logs are kept (Settings › General).</div>`;
    return html`<div class="scount">${plural(live, "live session")}${rogue ? html` · <b class="srogue">${rogue} rogue</b>` : ""}</div>
      ${rows.map(row => html`<div class=${"srow " + tone(row)} key=${(row.tmux || row.pid) + (row.startedAt || "")}>
        <span class="sdot" aria-hidden="true"></span>
        <div class="smain"><div class="sname">${row.own ? name(row) : html`<${sessionLink.link} id=${row.id} name=${name(row)} ended=${row.state === "ended"}/>`}</div>
          <div class="sfacts" title=${row.detail || ""}>${facts(row, when)}</div>
          ${(row.watchlog || []).map(line => html`<div class="sfacts">${line}</div>`)}</div>
        ${actions(row, local, onEndIt)}
      </div>`)}
      ${pages > 1 && html`<${pager.Pager} page=${page} pages=${pages} label="Sessions pages" attr="data-ses-page" onPage=${onPage}/>`}`;
  }

  const draw = (el, props) => render(html`<${Sessions} ...${props}/>`, el);

  // ---- the sheet: its frame, open and close, its reads ----
  let deps = null, shownPage = 1, stopReads = () => {}, back = null, last = "";
  const $ = id => document.getElementById(id);
  const shown = () => !!$("sessionsPanel") && $("sessionsPanel").classList.contains("open");
  const layer = () => shown() ? $("sessionsPanel") : null;

  async function load() {
    if (document.hidden) return;                        // a hidden page reads nothing: the next turn once it shows does
    try {
      const data = await api.get("/api/sessions", {page: shownPage});
      const text = JSON.stringify(data);
      if (text === last || !shown()) return;
      last = text; shownPage = data.page;
      $("sesPath").textContent = data.path ? `From ${data.path}, kept as long as the logs, and what runs now` : "";
      draw($("sesList"), Object.assign({}, data, {when: deps.when, local: deps.local, onPage: n => { shownPage = n; void load(); }, onEndIt: endIt}));
      deps.bind($("sesList"));                          // the page's own buttons: Open terminal, Stop, End session, Export
    } catch (failure) {
      if (!last) $("sesList").innerHTML = '<div class="errempty">The dashboard did not answer.</div>';
    }
  }
  async function exportSession(key, session) {          // Export: a session's history as Markdown, shown in Finder
    const [repo, pr] = key.split("#");
    const answer = await api.post("/api/terminal/export", {repo, pr: Number(pr), session: session || ""}).catch(e => ({message: e.message}));
    deps.toast(answer.message || "Export failed", !answer.ok);
  }
  async function endIt(row) {
    const choice = await ask({title: `End ${name(row)}?`, sub: "Its window closes, or its process stops, now. Nothing of it is kept. This cannot be undone.",
      buttons: [{label: "Cancel", value: "cancel"}, {label: "End it", value: "end", danger: true}], focus: "cancel"});
    if (choice !== "end") return;
    const answer = await api.post("/api/action", Object.assign({action: "end-rogue"}, row.pid ? {pid: row.pid} : {tmux: row.tmux}));
    deps.toast(answer.message || "End it failed", !answer.ok);
    void load();
  }
  function open() {
    if (!shown()) back = deps.remember();
    $("sessionsPanel").classList.add("open"); deps.syncLayers(); $("sesTitle").focus();
    last = ""; void load();
    stopReads(); stopReads = whileShown(load, EVERY);
  }
  function close() {
    if (!shown()) return false;
    stopReads();
    $("sessionsPanel").classList.remove("open"); deps.syncLayers();
    if (location.hash === "#sessions") history.replaceState(null, "", location.pathname + location.search);
    deps.giveBack(back); back = null;
    return true;
  }
  function count(slice) {                               // the Sessions link's and the panel row's number
    const {live = 0, rogue = 0} = slice || {};
    ["sessionsBtn", "panelSessions"].forEach(id => {
      const button = $(id);
      if (!button) return;
      const badge = rogue ? `<span class="badge err" title="rogue sessions">${rogue}</span>` : live ? `<span class="badge quiet">${live}</span>` : "";
      if (button.innerHTML !== "Sessions" + badge) button.innerHTML = "Sessions" + badge;   // as the Errors button's
      button.setAttribute("aria-label", `Sessions: ${plural(live, "live session")}` + (rogue ? `, ${rogue} rogue` : ""));
    });
  }

  // The sheet's frame after the page's, the link and the panel's row, the count from the store. deps: the page's
  // {remember, giveBack, syncLayers, top (its top layer), bind (its buttons), toast, when, local (on the Mac itself)}
  function mount(given) {
    deps = given;
    const frame = document.createElement("div");
    frame.className = "modal"; frame.id = "sessionsPanel";
    frame.innerHTML = `<div class="sheet" role="dialog" aria-modal="true" aria-labelledby="sesTitle">
      <div class="errhead"><div><h2 id="sesTitle" tabindex="-1">Sessions</h2><div class="path" id="sesPath"></div></div>
        <button id="sesClose">Close</button></div>
      <div id="sesList" aria-live="polite"></div></div>`;
    document.body.appendChild(frame);
    frame.addEventListener("click", e => { if (e.target === frame || e.target.closest("[data-session-view]")) close(); });   // a session link: the viewer opens, the sheet gives way
    document.addEventListener("keydown", e => {         // Escape closes it when it is on top; before the page's own keys
      if (e.key === "Escape" && deps.top() === frame && close()) { e.preventDefault(); e.stopImmediatePropagation(); }
    });
    $("sesClose").onclick = close;
    if ($("sessionsBtn")) $("sessionsBtn").onclick = open;
    if ($("panelSessions")) $("panelSessions").href = api.url("/") + "#sessions";   // the app opens the dashboard there
    store.subscribe("sessions", count);
    if (location.hash === "#sessions") setTimeout(open);   // once the page's script has run: open() uses its parts
  }

  const row = (more) => Object.assign({repo: "api", pr: 212, job: "review", model: "Opus", head: "1a2b3c4d", startedAt: "2026-10-06T14:41:00Z",
    endedAt: null, why: "", state: "running", until: null, rogue: "", own: "", actions: 23, units: 1240000,
    id: "api-212-review", tmux: "review-api-212", session: "s-1", can: {term: true, end: "review-stop", export: true, endIt: false}}, more);
  const list = (rows, more) => Object.assign({rows, page: 1, pages: 1, when: iso => iso.slice(11, 16),
    live: rows.filter(r => r.state !== "ended" && !r.own).length, rogue: rows.filter(r => r.rogue).length}, more);
  return Object.assign(part("sessions", {kind: "row", note: "Every Claude session, a row each.",
    lacks: {hover: "None. Not checked.", disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "panel sessions-frame", states: {
    normal: {...list([row(),
      row({repo: "web", pr: 77, job: "private review", state: "open", until: "2026-10-06T18:27:00Z", tmux: "review-web-77", can: {term: true, end: "review-close", export: true}}),
      row({repo: "billing", pr: 73, job: "review answering your session", state: "open", owes: true, tmux: "review-billing-73-2", can: {term: true, end: "review-close", export: true}}),
      row({pr: 209, state: "ended", endedAt: "2026-10-06T13:02:00Z", why: "finished: 2 findings", can: {export: true}}),
      row({pr: 205, job: "conflict pass", state: "ended", endedAt: "2026-10-06T11:15:00Z", why: "died: exit 1", actions: 3, units: 52000, can: {}})])},
    "a rogue one": list([row({rogue: "no record holds it", job: "", head: null, actions: null, units: null, tmux: "review-api-12", pr: 12, can: {endIt: true}}),
      row({rogue: "its window is gone", state: "ended", why: "its window is gone", can: {endIt: true}}),
      row({own: "the review timer", repo: null, pr: null, tmux: "pr-watch-timer", actions: null, units: null, can: {}}),
      row({own: "PR Watch's tmux server", repo: null, pr: null, tmux: null, pid: 4321, actions: null, units: null, can: {}})]),
    "none yet": list([]),
    "many pages": list([row()], {page: 2, pages: 3}),
  }}), {mount, open, close, shown, layer, count, exportSession, units, read: () => last !== ""});   // read: its list came since it opened
})();
