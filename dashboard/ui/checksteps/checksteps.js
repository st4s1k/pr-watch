// ---------- the check's steps: the panel the header's status opens (look: mockups/check-round) ----------
// The watcher writes each check's four steps as it goes (bin/checksteps/, in the status as "steps"); the chip says
// "step 2 of 4" while one runs, and its ▾ opens this panel: a row per step in the order the check runs them (✓ done,
// ● running, ○ waiting), its words and seconds, an amber line for what needs a look, and "› each PR" with a line per PR
// of what changed since the check before. After a check it stays as "Last check", with the next one's time and Check
// now. Esc or a click outside closes it. The maintainer, 2026-10-20: "lgtm" to the mockup; no timer of its own: it is
// drawn again at each read of the status. tail(steps, watcher) is the chip's words; toggle() the chip's click.
const checkSteps = (() => {
  const {html, render} = htmPreact;
  const MARKS = {done: "✓", running: "●", waiting: "○", failed: "✕", skipped: "–"};
  const two = n => String(n).padStart(2, "0");
  const hms = iso => { const d = new Date(iso); return `${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`; };
  const lapse = (from, to) => Math.max(0, Math.round((Date.parse(to) - Date.parse(from)) / 1000));
  let current = {steps: {}, watcher: {}}, open = false, folded = true, el = null;   // the last read, the panel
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
    return next ? `Next check ${hms(next).slice(0, 5)} · every ${timeText(every)}` : "";
  }

  const Row = ({step, prs, folded, onFold}) => html`<div class="cs-row" data-step=${step.key}>
    <span class=${"cs-mark " + step.state} aria-hidden="true">${MARKS[step.state]}</span>
    <div class="cs-what"><b class="cs-name">${step.name}</b>${step.summary ? html` · <span class=${step.state === "failed" ? "warn" : ""}>${step.summary}</span>` : null}
      ${(step.lines || []).map(line => html`<div class=${"cs-line" + (line.amber ? " warn" : "")}>${line.text}</div>`)}
      ${prs && prs.length ? html`<button class="cs-fold" aria-expanded=${!folded} onClick=${onFold}><span class=${caretUi.cls(!folded)} aria-hidden="true"></span>each PR</button>
        ${folded ? null : prs.map(pr => html`<div class=${"cs-pr" + (pr.said.some(s => s.amber) ? " warn" : "")}>${pr.repo} #${pr.number} · ${pr.said.map(s => s.text).join(" · ")}</div>`)}` : null}</div>
    <span class="cs-t">${["waiting", "skipped"].includes(step.state) ? "" : `${step.seconds} s`}</span></div>`;

  // steps: the status's "steps" ({} before the first check); watcher: the interval, the last end, the after-hours rule
  function Panel({steps, watcher, folded, onFold, onNow, now = new Date().toISOString()}) {
    const rows = steps.steps || [], foot = footWords(steps, watcher);
    const head = !rows.length ? ["No check yet", ""] : live(steps, watcher) ? ["This check", `started ${hms(steps.startedAt)} · ${lapse(steps.startedAt, now)} s so far`]
      : ["Last check", `${hms(steps.startedAt)} – ${steps.endedAt ? hms(steps.endedAt) : "…"} · ${lapse(steps.startedAt, steps.endedAt || now)} s`];
    return html`<div class="cs" role="group" aria-label="The check's steps">
      <div class="cs-head"><b>${head[0]}</b><span>${head[1]}</span></div>
      ${rows.map(step => html`<${Row} key=${step.key} step=${step} prs=${step.key === "github" ? steps.prs : null} folded=${folded} onFold=${onFold}/>`)}
      <div class="cs-foot">${foot ? foot + " · " : ""}<button class="cs-now" onClick=${onNow}>Check now</button></div></div>`;
  }

  const chip = () => document.getElementById("chip");
  function draw() {
    const onNow = () => { close(); document.getElementById("runBtn").click(); };
    render(html`<${Panel} ...${current} folded=${folded} onFold=${() => { folded = !folded; draw(); if (typeof panelSize === "function") panelSize(); }} onNow=${onNow}/>`, el);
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

  const step = (key, name, state, seconds, summary = "", lines = []) => ({key, name, state, seconds, summary, startedAt: "2026-10-20T14:58:02Z", lines});
  const line = (text, amber = false) => ({text, amber});
  const prs = [{repo: "api", number: 12, said: [line("pushed abc1234")]}, {repo: "web", number: 8, said: [line("no change")]}];
  const done = [step("github", "Read GitHub", "done", 15, "2 repos, 9 PRs", [line("api: 6 PRs · 4 s"), line("web: 3 PRs · 5 s")]),
    step("cards", "Write the cards", "done", 5, "9 cards"),
    step("act", "Act on each PR", "done", 12, "", [line("Auto-rebase: nothing to move"), line("Reviews: api #12 started · 2 in line"),
      line("Auto-merge: web #8 not merged: not mergeable", true), line("Auto-push: nothing new")]),
    step("jira", "Read Jira", "done", 6, "7 tickets")];
  const over = {startedAt: "2026-10-20T14:58:02Z", endedAt: "2026-10-20T14:58:40Z", prs};
  const state = (more, w = {interval: 300, lastEnd: "2026-10-20T14:58:40Z"}) => ({steps: Object.assign({}, over, more), watcher: w, folded: true, onFold: () => {}, onNow: () => {}});
  return Object.assign(part("checkSteps", {draw: (target, props) => render(html`<${Panel} ...${props}/>`, target), frame: "checksteps-frame", states: {
    "running": state({endedAt: null, steps: [done[0], step("cards", "Write the cards", "running", 0), step("act", "Act on each PR", "waiting", 0), step("jira", "Read Jira", "waiting", 0)],
      last: {startedAt: "2026-10-20T14:50:00Z", endedAt: "2026-10-20T14:50:38Z"}}, {interval: 300, checking: true}),
    "done": state({steps: done}),
    "amber: a repo failed": state({steps: [Object.assign({}, done[0], {lines: [line("api: 6 PRs · 4 s"), line("web: failed: HTTP 502", true)]}), ...done.slice(1)]}),
    "each PR open": Object.assign(state({steps: done}), {folded: false}),
    "no Jira login": state({steps: [...done.slice(0, 3), step("jira", "Read Jira", "skipped", 0, "not set up")]}),
    "manual": state({steps: done}, {interval: 0}),
  }}), {tail, toggle, room});
})();
