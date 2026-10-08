// ---------- A card's review stages on one line: Next check, Queue, Get code, Review, Result ----------
// The maintainer: "when I toggle Auto-review, no idea what's going on, what is being prepared, what are the stages of
// autoreview, at what stage am I now?". Under a card's first line, five points joined by a line: done green ✓, the
// current one a blue ring, waiting hollow, under each its name and a few words. The running review's ring is cut in one
// part per step of the review ("3 steps ring"): done blue, skipped dim, the current one breathing, the rest grey; any
// other current point's ring is whole and breathes. The result's point: amber findings, green nothing found, red a
// pass that stopped before its end; on yours it counts the teammates' open comments too ("3 findings · 4 from
// reviewers", or "4 from reviewers" alone: ui/teamcomments/), never "Nothing open" while one is. Shown while a review
// waits or runs
// (also Review now's), while the next check queues it (yours: nextCheckQueues), and after a review here on a card
// automatic review handles (autoHandled: bin/autohandled.py), until the next pass. stages() builds them from what the
// status already has (the watcher's next check, the queue entry and its preparing mark, bin/preparing.py, the
// review's record and lock, the last review); html() draws them; tick() moves the countdown; nextIn() is the seconds
// to the next check, the header's chip's too. props.page: the page's when, span and countdown.
const stageLine = (() => {
  const NAMES = ["Next check", "Queue", "Get code", "Review", "Result"];
  const GETTING = {clone: () => "cloning the repo", fetch: head => `fetching ${head}`, start: () => "starting the reviewer"};
  const MARK = {green: "✓", red: "!"};                  // amber: its number of findings
  const GAP = 7;                                        // degrees cut off each end of a ring's part
  const short = head => String(head || "").slice(0, 7);
  const findings = n => `${n} finding${n === 1 ? "" : "s"}`;
  const between = (page, from, to) => from && to ? page.span(Math.max(0, Math.round((Date.parse(to) - Date.parse(from)) / 1000))) : "";
  const waited = (page, from, to) => between(page, from, to) ? `waited ${between(page, from, to)}` : "taken";   // an older record
  const review = b => b && !b.checks && !b.conflict ? b : null;   // a short pass (a failing check's, a conflict's) is none
  // the seconds to the next check, from the last one's end as the watcher counts (the chip's too); 0: due
  const nextIn = w => w.lastEnd ? Math.round((Date.parse(w.lastEnd) + (w.interval || 60) * 1000 - Date.now()) / 1000) : 0;

  function nextWords(w, page) {                         // the Next check point's words while it is the current one
    if (!w || w.off) return "the watcher is off";
    if (!w.running) return "the watcher is stopped";
    if (w.checking || w.asked) return "checking now";   // asked: Check now, or a switch just turned on
    if (Number(w.interval) === 0) return "Check now";   // Manual
    if (w.afterHours) return w.afterHours.next ? `at ${page.when(w.afterHours.next)} · or Check now` : "Check now";
    const left = nextIn(w);
    return left > 0 ? `in ${page.countdown(left)} · or Check now` : "checking now";
  }

  function result(pr, open, mine) {                     // {tone, words, mark} of the last review here, or null: none
    if (open && !open.reviewed) return {tone: "red", words: "stopped before its end"};   // its window open, no finished steps
    const r = pr.review;
    if (mine && r) {                                    // your private review, of an older head too until the next pass
      const all = r.findings || [], left = all.filter(f => !f.mark).length, team = teamUi.open(pr).length;
      const words = [left && findings(left), team && `${team} from reviewers`].filter(Boolean).join(" · ");
      return left + team ? {tone: "amber", words, mark: String(left + team)}
        : {tone: "green", words: all.length ? "Nothing open" : "Nothing found"};
    }
    if (mine || !(open || pr.past)) return null;        // others': a review of this Mac's
    return pr.readyAt ? {tone: "green", words: "Nothing found"}
      : pr.myOpenThreads ? {tone: "amber", words: findings(pr.myOpenThreads), mark: String(pr.myOpenThreads)}
      : {tone: "green", words: pr.reviewDecision === "APPROVED" ? "Approved" : "Reviewed"};
  }

  function stages(pr, props) {                          // props: {watcher, queueWords, mine, page}; null: no line
    const b = review(pr.background), q = pr.queued, run = !!b && b.phase === "reviewing" || !!pr.liveLock;   // a lock
    const open = run ? null : b, pass = (run ? b : open || pr.past) || {};   // read from GitHub: no record here
    const lock = pr.lock && pr.lock.step ? pr.lock : run && b && b.progress || {};
    const got = !run && q && q.preparing, next = props.mine && !!pr.nextCheckQueues;   // in Manual: Check now's check
    const res = run || q || next || !pr.autoHandled ? null : result(pr, open, props.mine);
    const at = run ? (lock.step ? 3 : 2) : got ? 2 : q ? 1 : next ? 0 : res ? 4 : -1;   // the current one; 4: all done
    if (at < 0) return null;
    const head = short(run || q ? pr.head : pass.head || (pr.review || {}).head || pr.head);
    const queuedAt = q ? q.at : pass.queuedAt, page = props.page;
    const done = [queuedAt ? `seen ${page.when(queuedAt)}` : "seen", got ? waited(page, q.at, got.at) : waited(page, pass.queuedAt, pass.startedAt),
      head || "done", between(page, pass.startedAt, pass.endedAt || pass.at) || "done"];
    const now = [nextWords(props.watcher, page), props.queueWords || "queued", got ? GETTING[got.what](head) : "starting the reviewer",
      [(lock.detail || "").split(" · ").pop() || lock.name, `step ${lock.step} of ${lock.of || 6}`].filter(Boolean).join(" · ")];
    return NAMES.map((name, i) => i === 4 && res ? Object.assign({name, state: "res"}, res)
      : i < at ? {name, state: "done", words: done[i]}
      : i === at ? {name, state: "now", words: now[i], parts: i === 3 ? cardSteps.parts(lock) : ["now"]}   // ui/cardsteps/
      : {name, state: "wait", words: i === 3 ? "6 steps" : ""});
  }

  const on = deg => [Math.cos, Math.sin].map(f => (12 + 9 * f(deg * Math.PI / 180)).toFixed(2)).join(" ");   // a point of the ring
  // the blue dot (6 px in the 22 px ring) and its glow, a filter as the CSS 0 0 6px was (6.55 of the 24 units), in the
  // ring's own SVG: WebKit drew a dot of its own half a pixel aside. An id per card: url() finds a filter by id
  const glow = id => `<filter id="${id}" x="-12" y="-12" width="48" height="48" filterUnits="userSpaceOnUse"`
    + ` color-interpolation-filters="sRGB"><feDropShadow class="stlglow" dx="0" dy="0" stdDeviation="6.55"/></filter>`;
  const glowId = (pr, props) => `stlglow-${props.mine ? "mine" : "prs"}-${pr.repo}-${pr.number}`.replace(/[^\w-]/g, "-");
  function ring(parts, id) {                            // the current point: one arc per part (done, now, skip, "" waiting); one: whole
    const each = 360 / parts.length, arc = (kind, i) => `<path class="${kind || "wait"}" d="M${on(i * each - 90 + GAP)}`
      + ` A9 9 0 0 1 ${on((i + 1) * each - 90 - GAP)}"/>`;
    return `<svg viewBox="0 0 24 24" aria-hidden="true">${glow(id)}${parts.length > 1 ? parts.map(arc).join("")
      : `<circle class="${parts[0] || "wait"}" cx="12" cy="12" r="9"/>`}<circle class="stldot" cx="12" cy="12" r="3.27" filter="url(#${id})"/></svg>`;
  }

  const point = (s, id) => s.state === "done" ? "✓" : s.state === "now" ? ring(s.parts, id) : s.state === "res" ? s.mark || MARK[s.tone] : "";
  const item = id => s => `<li class="${s.state === "res" ? `res ${s.tone}` : s.state}"><span class="p${s.parts ? " stlring" : ""}">${point(s, id)}</span>`
    + `<b>${esc(s.name)}</b><small${s.state === "now" && s.name === NAMES[0] ? " data-stage-next" : ""}>${esc(s.words)}</small></li>`;

  function html(pr, props) {                            // "" for no line
    const list = stages(pr, props);
    if (!list) return "";
    return `<ol class="api" aria-label="Review stages">${list.map(item(glowId(pr, props))).join("")}</ol>`;
  }

  function tick(root, watcher, page) {                  // each second: the next check's countdown
    root.querySelectorAll("[data-stage-next]").forEach(el => { const text = nextWords(watcher, page); if (el.textContent !== text) el.textContent = text; });
  }

  const ago = m => new Date(Date.now() - m * 60e3).toISOString(), pr = {head: "05cea1e", autoHandled: true};   // the gallery's
  const page = {when: stamp => stamp.slice(11, 16), span: s => `${Math.round(s / 60)} min`, countdown: s => `${Math.ceil(s / 60)} min`};
  const watcher = {running: true, interval: 300, lastEnd: ago(2)}, mine = {watcher, mine: true, page};
  const ran = {phase: "reviewing", startedAt: ago(6), queuedAt: ago(9)}, past = {at: ago(0), startedAt: ago(6), queuedAt: ago(9), reviewed: {}};
  const draw = (el, props) => { el.innerHTML = html(props.pr, props.props); };
  const states = {
    "next check": {pr: Object.assign({nextCheckQueues: true}, pr), props: mine},
    "queued": {pr: Object.assign({queued: {at: ago(9), place: 2}}, pr), props: Object.assign({queueWords: "2nd · 2 workers, both busy"}, mine)},
    "getting its code": {pr: Object.assign({queued: {at: ago(9), preparing: {what: "fetch", at: ago(6)}}}, pr), props: mine},
    "reviewing": {pr: Object.assign({background: Object.assign({progress: {step: 3, of: 6, detail: "reading the code"}}, ran)}, pr), props: mine},
    "a step skipped": {pr: Object.assign({background: Object.assign({progress: {step: 3, of: 6, detail: "reading the code",
      steps: ["done", "skipped", "working", "waiting", "waiting", "waiting"].map(state => ({state}))}}, ran)}, pr), props: mine},
    "1 finding": {pr: Object.assign({past, review: {findings: [{id: "f1"}]}}, pr), props: mine},
    "nothing found": {pr: Object.assign({past, review: {findings: []}}, pr), props: mine},
    "comments from reviewers": {pr: Object.assign({past, review: {findings: [{id: "f1", mark: "done"}]}, fromReviewers: {changesRequested: [],
      threads: [{id: "PRRT_1", by: "lena", comments: []}, {id: "PRRT_2", by: "sam", comments: []}]}}, pr), props: mine},
    "stopped": {pr: Object.assign({background: Object.assign({}, ran, {phase: "open", endedAt: ago(1)})}, pr), props: mine},
  };
  Object.values(states).forEach((state, i) => { state.pr.number = i + 1; });   // each its own glow id
  return Object.assign(part("stageline", {draw, frame: "stageline-frame", states}), {stages, html, tick, nextIn});
})();
