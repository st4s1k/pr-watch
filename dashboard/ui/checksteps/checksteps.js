// ---------- the check's steps: the panel the header's status opens (look: mockups/check-round) ----------
// The watcher writes each check's four steps as it goes (bin/checksteps/, in the status as "steps"); the chip says
// "step 2 of 4" while one runs, and its ▾ opens this panel: a row per step in the order the check runs them (✓ done,
// ● running, ○ waiting), its words and seconds, an amber line for what needs a look; Read GitHub's has a row per repo on
// one time scale, each opening to its calls and PRs (ui/checksteps/readrows.js). After a check it stays as "Last check", with the next one's time and Check
// now. Esc or a click outside closes it. The maintainer, 2026-10-20: "lgtm" to the mockup; no timer of its own: it is
// drawn again at each read of the status. tail(steps, watcher) is the chip's words; toggle() the chip's click.
const checkSteps = (() => {
  const {html, render} = htmPreact;
  const MARKS = {done: "✓", running: "●", waiting: "○", failed: "✕", skipped: "–"};
  const two = n => String(n).padStart(2, "0");
  const hms = iso => { const d = new Date(iso); return `${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`; };
  const lapse = (from, to) => Math.max(0, Math.round((Date.parse(to) - Date.parse(from)) / 1000));
  let current = {steps: {}, watcher: {}}, open = false, opened = [], el = null;   // the last read, the panel, the repos open
  const live = (steps, w) => !!w.checking && runningAt(steps) >= 0;   // a check cut short never says "so far" for good
  const runningAt = steps => steps.steps && !steps.endedAt ? steps.steps.findIndex(s => s.state === "running") : -1;

  // the chip's tail while a check runs: " · step 2 of 4"
  function tail(steps, watcher) {
    current = {steps: steps || {}, watcher: watcher || {}};
    if (open) draw();
    const at = watcher && watcher.checking ? runningAt(current.steps) : -1;
    return at >= 0 && at < 3 ? ` · step ${at + 1} of 4` : "";
  }

  // the foot: while a check runs the last one's times; else when the next one is and how often (Manual: none)
  function footWords(steps, w) {
    const every = w.afterHours ? Number(w.afterHours.every) : Number(w.interval), last = steps.last;
    if (w.off) return "";
    if (live(steps, w)) return last && last.endedAt ? `Last check ${hms(last.startedAt)} – ${hms(last.endedAt)} · ${lapse(last.startedAt, last.endedAt)} s` : "";
    if (!every) return w.afterHours ? `Manual until ${w.afterHours.from}` : "Manual: only Check now checks";
    const next = w.afterHours ? Date.parse(w.afterHours.next) : Date.parse(w.lastEnd) + every * 1000;
    return next ? `Next check ${hms(next).slice(0, 5)} · ${timeText(every)} between checks` : "";
  }

  const Row = ({step, prs, opened, onOpen}) => html`<div class="cs-row" data-step=${step.key}>
    <span class=${"cs-mark " + step.state} aria-hidden="true">${MARKS[step.state]}</span>
    <div class="cs-what"><b class="cs-name">${step.name}</b>${step.summary ? html` · <span class=${step.state === "failed" ? "warn" : ""}>${step.summary}</span>` : null}${step.atOnce ? html` · <span class="cs-note">${step.atOnce} at once</span>` : null}
      ${step.key === "github" ? html`<${readRows.Body} step=${step} prs=${prs} opened=${opened} onOpen=${onOpen}/>`
        : (step.lines || []).map(line => html`<div class=${"cs-line" + (line.amber ? " warn" : "")}>${line.text}</div>`)}</div>
    <span class="cs-t">${["waiting", "skipped"].includes(step.state) ? "" : `${Math.round(step.seconds * 10) / 10} s`}</span></div>`;

  // steps: the status's "steps" ({} before the first check); watcher: the interval, the last end, the after-hours rule
  function Panel({steps, watcher, opened, onOpen, onNow, now = new Date().toISOString()}) {
    const rows = steps.steps || [], foot = footWords(steps, watcher);
    const head = !rows.length ? ["No check yet", ""] : live(steps, watcher) ? ["This check", `started ${hms(steps.startedAt)} · ${lapse(steps.startedAt, now)} s so far`]
      : ["Last check", `${hms(steps.startedAt)} – ${steps.endedAt ? hms(steps.endedAt) : "…"} · ${lapse(steps.startedAt, steps.endedAt || now)} s`];
    return html`<div class="cs" role="group" aria-label="The check's steps">
      <div class="cs-head"><b>${head[0]}</b><span>${head[1]}</span></div>
      ${rows.map(step => html`<${Row} key=${step.key} step=${step} prs=${steps.prs} opened=${opened} onOpen=${onOpen}/>`)}
      <div class="cs-foot">${foot ? foot + " · " : ""}<button class="cs-now" onClick=${onNow}>Check now</button></div></div>`;
  }

  const chip = () => document.getElementById("chip");
  function draw() {
    const onNow = () => { close(); document.getElementById("runBtn").click(); };
    const onOpen = name => { opened = opened.includes(name) ? opened.filter(one => one !== name) : [...opened, name]; draw(); if (typeof panelSize === "function") panelSize(); };
    render(html`<${Panel} ...${current} opened=${opened} onOpen=${onOpen} onNow=${onNow}/>`, el);
    const box = chip().getBoundingClientRect(), width = Math.min(560, innerWidth - 16);
    Object.assign(el.style, {top: `${Math.round(box.bottom + 6)}px`, width: `${width}px`,
      left: `${Math.round(Math.max(8, Math.min(box.left, innerWidth - width - 8)))}px`,
      maxHeight: typeof PANEL !== "undefined" && PANEL ? "none" : `${innerHeight - box.bottom - 16}px`});   // the menu-bar panel grows instead
  }
  function toggle() {
    if (!el) { el = Object.assign(document.createElement("div"), {id: "checkSteps", className: "checksteps", hidden: true}); document.body.append(el); }
    open = el.hidden;
    el.hidden = !open;
    chip().setAttribute("aria-expanded", String(open));
    if (open) draw();
    if (typeof panelSize === "function") panelSize();   // the menu-bar panel grows to hold it
  }
  const close = () => { if (open) toggle(); };
  const room = () => open ? Math.ceil(el.getBoundingClientRect().bottom + scrollY) + 8 : 0;   // the px a menu-bar panel needs
  floatMenu.outside(e => { if (open && !el.contains(e.target) && !chip().contains(e.target)) close(); });
  document.addEventListener("keydown", e => { if (open && e.key === "Escape") { close(); chip().focus(); } });

  const step = (key, name, state, seconds, summary = "", lines = [], more = {}) => Object.assign({key, name, state, seconds, summary, startedAt: "2026-10-20T14:58:02Z", lines}, more);
  const line = (text, amber = false) => ({text, amber});
  const t = s => new Date(Date.parse("2026-10-20T14:58:02Z") + s * 1000).toISOString();   // s after the check began
  const call = (name, from, to, tries = 1, slow = tries > 1) => ({name, start: t(from), end: t(to), tries, slow});
  const repo = (name, from, to, calls = [call("GraphQL", from, to)], more = {}) => Object.assign({name, start: t(from), end: t(to), error: null, slow: false, calls}, more);
  const said = (repo, number, text) => ({repo, number, said: [line(text)]});
  const repos = [repo("api", 1, 4), repo("auth", 1, 3), repo("billing", 1, 10, [call("GraphQL", 1, 2.9), call("main branch CI", 3.1, 8.9, 3), call("authors' names", 9.1, 10)], {slow: true}),
    repo("docs", 1, 3.5), repo("infra", 3, 4.5), repo("mobile", 3.5, 6), repo("reports", 4, 6), repo("search", 4.5, 7.5), repo("web", 6, 8)];
  const prs = [said("billing", 163, "no change"), said("mobile", 125, "check failed"), said("reports", 108, "no change"),
    said("reports", 109, "no change"), said("reports", 110, "new push"), said("reports", 111, "no change")];
  const done = [step("github", "Read GitHub", "done", 11, "9 repos, 19 PRs", [line("billing: 1 PR · 9 s")], {repos, atOnce: 4}),
    step("cards", "Write the cards", "done", 5, "19 cards"),
    step("act", "Act on each PR", "done", 12, "", [line("Auto-rebase: nothing to move"), line("Reviews: nothing new"),
      line("Auto-merge: reports #110 not merged: not mergeable", true), line("Auto-push: nothing new")]),
    step("jira", "Read Jira", "done", 6, "7 tickets")];
  const over = {startedAt: "2026-10-20T14:58:02Z", endedAt: "2026-10-20T14:58:40Z", prs};
  const WATCHER = {interval: 300, lastEnd: "2026-10-20T14:58:40Z"};
  const state = (more, w = WATCHER, opened = []) => ({steps: Object.assign({}, over, more), watcher: w, opened, onOpen: () => {}, onNow: () => {}});
  const failed = [Object.assign({}, done[0], {repos: repos.map(r => r.name === "auth" ? repo("auth", 1, 2, [], {error: "HTTP 502"}) : r)}), ...done.slice(1)];
  return Object.assign(part("checkSteps", {kind: "dialog", note: "The check's steps, opened from the header.", draw: (target, props) => render(html`<${Panel} ...${props}/>`, target), frame: "checksteps-frame", states: {
    "running": state({endedAt: null, steps: [done[0], step("cards", "Write the cards", "running", 0), step("act", "Act on each PR", "waiting", 0), step("jira", "Read Jira", "waiting", 0)],
      last: {startedAt: "2026-10-20T14:50:00Z", endedAt: "2026-10-20T14:50:38Z"}}, {interval: 300, checking: true}),
    "done": state({steps: done}),
    "repo open": state({steps: done}, undefined, ["billing", "reports"]),
    "a repo failed": state({steps: failed}),
    "no Jira login": state({steps: [...done.slice(0, 3), step("jira", "Read Jira", "skipped", 0, "not set up")]}),
    "manual": state({steps: done}, {interval: 0}),
  }}), {tail, toggle, room});
})();
