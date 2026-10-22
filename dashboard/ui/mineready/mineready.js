// ---------- My PRs: ready, or what is missing and who acts ----------
// The maintainer (2026-10-19): "the question is when it is really ready, when there are no comments, no gaps, no
// dependencies, nothing to discuss with architector, everything is green and it satisfies everything". The server
// decides (bin/myprs/ready.py, pr.ready: {ready, approval, missing: [{point, kind, say, owner, act?}]}); this part only says
// it. line(): the opened card's first part, a checklist (S3 of mockups/ready-lines; the maintainer, 2026-10-20: "me
// too s3"): "Ready" in green or "Not ready" in amber, then a row per point of ready.py and the approval: its name, its
// mark (green dot done, amber spinner while a required check runs, amber dot to act, grey ring waiting), its words and
// its owner. row(): the closed row's line under its state's words, "ready" or the
// first missing point; "" where the state's own line stays (a review that runs or waits in line has its queue's);
// a required check that runs says it as ui/cirunning/ does. yours(): a missing point is yours (or the PR has no
// readiness yet): when none is, a session or someone else owns them all and it is never "Your move" (ui/minemove/'s row()). calm(): a clean
// card whose Review, Comments or Criteria has a gap says "Not ready" in amber, never "Nothing open". A point that is yours
// says what you do (its act: "you · Push"). The page's esc; when is a prop.
const mineReady = (() => {
  const OWN_LINE = ["reviewing", "unreviewed"];        // their states say it themselves: the queue, the run (ui/minerow/)
  const first = pr => ((pr.ready || {}).missing || [])[0] || null;
  const bare = m => m.say.endsWith(` · ${m.owner}`) ? m.say.slice(0, -(m.owner.length + 3)) : m.say;   // the words without their owner
  const APPROVAL = {kind: "approval", say: "a teammate's approval", short: "an approval", owner: "teammate"};
  const SHORT = {base: m => `after ${m.owner}`, fixed: m => m.say.split(" \u00b7 ")[0]};   // Merge's label for a point, by kind; else its words
  function points(pr) {                                 // the open points in the checklist's order, then the approval: the one source of the header and Merge's label; null while the server has not said
    const r = pr.ready;
    if (!r) return null;
    const open = [...r.missing].sort((a, b) => a.point - b.point).map(m => Object.assign({short: (SHORT[m.kind] || bare)(m)}, m));
    return r.approval ? open : [...open, APPROVAL];
  }
  function header(pr, when) {                           // "Waits for #109 to merge, then a teammate's approval"
    const [one, ...more] = points(pr);
    const said = one.act ? `${one.say}: ${one.act}` : one.say;   // "It is a draft \u00b7 you: Mark it ready on GitHub"
    const head = one.kind === "approval" ? `Waits for ${one.say}` : one.kind === "running" && ciRunning.waits(pr, when) || said;
    return [head, ...more.map(m => bare(m).replace(/^Waits for /, ""))].join(", then ");
  }
  const POINTS = [[1, "Review", "nothing open"], [2, "Comments", "none open"], [3, "Criteria", "all met"], [4, "Waits", "nothing"],
    [5, "Questions", "none open"], [6, "Checks", "all green"], [7, "Your call", "nothing"]];   // ready.py's order; its words while the point holds
  const SAID = ["go"];                                  // its act is the card's sentence (ui/waitmark/)
  const MARK = {running: "run", reviewing: "run", wait: "wait", base: "wait", readers: "wait", fixed: "wait"};   // the rest: someone must act
  const STRENGTH = ["wait", "run", "act"];              // the strongest mark of a point's items shows
  const mark = m => MARK[m.kind] || "act";
  const SPINNER = '<svg class="spin" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M8 2a6 6 0 1 0 6 6"/></svg>';   // the page's ICON.spinner; the gallery has no ICON
  const rowOf = (name, kind, says, who) => `<span class="mrname">${esc(name)}</span><span class="mrmark mr-${kind}">${kind === "run" ? SPINNER : ""}</span>`
    + `<span class="mrsay">${esc(says)}</span><span class="mrwho">${esc(who)}</span>`;
  function since(pr, when) {                            // "since 22:23" of the first required check that runs, else GitHub
    const c = ciRunning.runs(pr).find(one => one.since);
    return c && when ? `since ${when(c.since)}` : "GitHub";
  }
  function pointRow(pr, when, [n, name, held]) {        // one point: done, or its items' words and owners
    const items = pr.ready.missing.filter(m => m.point === n);
    if (!items.length) return rowOf(name, "ok", held, "");
    const who = m => m.kind === "running" ? since(pr, when) : m.act && m.owner === "you" && !SAID.includes(m.kind) ? `you \u00b7 ${m.act}` : m.owner;   // a running check: since when; yours: what you do
    const owners = [...new Set(items.map(who).filter(Boolean))];
    const kind = items.map(mark).sort((a, b) => STRENGTH.indexOf(b) - STRENGTH.indexOf(a))[0];
    return rowOf(name, kind, items.map(bare).join(" \u00b7 "), owners.join(" \u00b7 "));
  }
  function line(pr, when) {                             // HTML; "" while the server has not said
    const r = pr.ready;
    if (!r) return "";
    const rows = POINTS.map(p => pointRow(pr, when, p));
    rows.push(r.approval ? rowOf("Approval", "ok", "approved", "") : rowOf("Approval", "wait", "waits for a teammate", "teammate"));
    return `<div class="mready"><p class="mrhead"><b class="${r.ready ? "ok" : "no"}">${r.ready ? "Ready" : "Not ready"}</b></p>`
      + `<div class="mrgrid">${rows.join("")}</div>`
      + (r.headsUp || []).map(h => `<p class="mrheads">Heads-up: ${esc(h)}</p>`).join("") + "</div>";   // a doc lag: no point
  }
  function row(pr, when) {                              // plain text: the closed row's line, or ""
    const r = pr.ready;
    if (!r) return "";
    if (r.ready && r.approval) return "ready";
    if (OWN_LINE.includes(points(pr)[0].kind)) return "";
    return header(pr, when);
  }
  const yours = pr => !first(pr) || pr.ready.missing.some(m => m.owner === "you");   // one point is yours, or nothing is missing
  const owned = pr => yours(pr) ? null : first(pr);    // all the points are a session's or someone else's: the first, else null

  function calm(pr, s) {                               // a clean card with a gap in Review, Comments or Criteria is not "Nothing open"
    const gap = s.kind === "clean" && ((pr.ready || {}).missing || []).some(m => m.point >= 1 && m.point <= 3);
    return gap ? Object.assign({}, s, {word: "Not ready", colour: "amber", needs: yours(pr), rank: 0}) : s;
  }

  const draw = (el, {pr}) => { el.innerHTML = line(pr, () => "22:23"); };
  const missing = (...says) => says.map((say, i) => ({point: i + 1, kind: "x", say, owner: "Fixing #107"}));
  return Object.assign(part("mineready", {draw, frame: "panel mineready-frame", states: {
    "ready": {pr: {ready: {ready: true, approval: true, missing: []}}},
    "ready, no approval": {pr: {ready: {ready: true, approval: false, missing: []}}},
    "not ready, 3 points": {pr: {ready: {ready: false, approval: true, missing: missing("2 findings · Fixing #107",
      "1 comment open · Fixing #107", "Conflicts with main · Fixing #107")}}},
    "yours, with what to do": {pr: {ready: {ready: false, approval: true, missing: [{point: 3, kind: "fixed",
      say: "AC 9 fixed in aa8e194 \u00b7 the next review confirms", owner: ""}, {point: 4, kind: "draft", say: "It is a draft \u00b7 you",
      owner: "you", act: "Mark it ready on GitHub"}]}}},
    "a check runs, no approval": {pr: {ready: {ready: false, approval: false, missing: [{point: 6, kind: "running",
      say: "test running", owner: "GitHub"}]}, ci: {runningChecks: [{name: "test", required: true, since: "2026-10-20T20:23:00Z"}]}}},
    "ready, a decision the architecture has yet to say": {pr: {ready: {ready: true, approval: true, missing: [],
      headsUp: ["architecture not yet updated for cancels after check-in"]}}},
    "the architecture against a decision": {pr: {ready: {ready: false, approval: true, missing: [{point: 5, kind: "against",
      say: "The architecture now differs from 1 decision · the architect", owner: "the architect"}]}}},
  }}), {line, row, yours, owned, points, calm});
})();
