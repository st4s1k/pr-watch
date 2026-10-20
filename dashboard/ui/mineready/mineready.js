// ---------- My PRs: ready, or what is missing and who acts ----------
// The maintainer (2026-10-19): "the question is when it is really ready, when there are no comments, no gaps, no
// dependencies, nothing to discuss with architector, everything is green and it satisfies everything". The server
// decides (bin/myprs/ready.py, pr.ready: {ready, approval, missing: [{point, kind, say, owner}]}); this part only says
// it. line(): the opened card's first line, "Ready." in green (+ "· waits for an approval" while it has none), else "Not
// ready:" and each missing point with its owner. row(): the closed row's line under its state's words, "ready" or the
// first missing point; "" where the state's own line stays (a review that runs or waits in line has its queue's);
// a required check that runs says it as ui/cirunning/ does. yours(): a missing point is yours (or the PR has no
// readiness yet): when none is, a session or someone else owns them all and it is never "Your move" (ui/minemove/'s row()). The page's esc.
const mineReady = (() => {
  const OWN_LINE = ["reviewing", "unreviewed"];        // their states say it themselves: the queue, the run (ui/minerow/)
  const first = pr => ((pr.ready || {}).missing || [])[0] || null;
  const approval = r => r.approval ? "" : " · waits for an approval";

  const bare = m => m.say.endsWith(` · ${m.owner}`) ? m.say.slice(0, -(m.owner.length + 3)) : m.say;   // the words without their owner
  function said(missing) {                              // each owner once: "a · b · Owner", the next owner's points after "; "
    const groups = [];
    for (const m of missing) {
      const named = m.say !== bare(m), group = groups.find(g => g.owner === m.owner && g.named === named);
      if (group) group.says.push(bare(m)); else groups.push({owner: m.owner, named, says: [bare(m)]});
    }
    return groups.map(g => g.says.join(" · ") + (g.named ? ` · ${g.owner}` : "")).join(" · ");
  }
  function line(pr) {                                   // HTML; "" while the server has not said
    const r = pr.ready;
    if (!r) return "";
    return r.ready ? `<p class="mready"><b class="ok">Ready.</b>${esc(approval(r))}</p>`
      : `<p class="mready">Not ready: ${esc(said(r.missing))}</p>`;
  }
  function row(pr, when) {                              // plain text: the closed row's line, or ""
    const r = pr.ready, one = first(pr);
    if (!r) return "";
    if (r.ready) return `ready${approval(r)}`;
    if (OWN_LINE.includes(one.kind)) return "";
    return one.kind === "running" && ciRunning.waits(pr, when) || one.say;
  }
  const yours = pr => !first(pr) || pr.ready.missing.some(m => m.owner === "you");   // one point is yours, or nothing is missing
  const owned = pr => yours(pr) ? null : first(pr);    // all the points are a session's or someone else's: the first, else null

  const draw = (el, {pr}) => { el.innerHTML = line(pr); };
  const missing = (...says) => says.map((say, i) => ({point: i + 1, kind: "x", say, owner: "Fixing #107"}));
  return Object.assign(part("mineready", {draw, frame: "panel mineready-frame", states: {
    "ready": {pr: {ready: {ready: true, approval: true, missing: []}}},
    "ready, no approval": {pr: {ready: {ready: true, approval: false, missing: []}}},
    "not ready, 3 points": {pr: {ready: {ready: false, approval: true, missing: missing("2 findings · Fixing #107",
      "1 comment open · Fixing #107", "Conflicts with main · Fixing #107")}}},
  }}), {line, row, yours, owned});
})();
