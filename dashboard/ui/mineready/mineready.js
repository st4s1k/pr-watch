// ---------- My PRs: ready, or what is missing and who acts ----------
// The maintainer (2026-10-19): "the question is when it is really ready, when there are no comments, no gaps, no
// dependencies, nothing to discuss with architector, everything is green and it satisfies everything". The server
// decides (bin/myprs/ready.py, pr.ready: {ready, approval, missing: [{point, kind, say, owner, act?}]}); this part only says
// it. points(): the open points in ready.py's order, then the approval, each with its short words: the one source of
// the closed row's line, Merge's label (ui/minestrip/) and the Not ready fold (ui/readyfold/). row(): the closed
// row's line under its state's words, "ready" or the first missing point; "" where the state's own line stays (a review
// that runs or waits in line has its queue's); a required check that runs says it as ui/cirunning/ does. yours(): a
// missing point is yours (or the PR has no readiness yet): when none is, a session or someone else owns them all and it
// is never "Your move" (ui/minemove/'s row()). calm(): a clean card whose Review, Comments or Criteria has a gap says
// "Not ready" in amber, never "Nothing open". The page's esc; when is a prop.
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
  const ownLine = pr => !!pr.ready && !!points(pr)[0] && OWN_LINE.includes(points(pr)[0].kind);   // the state says it itself
  function row(pr, when) {                              // plain text: the closed row's line, or ""
    const r = pr.ready;
    if (!r) return "";
    if (r.ready && r.approval) return "ready";
    if (ownLine(pr)) return "";
    return header(pr, when);
  }
  const yours = pr => !first(pr) || pr.ready.missing.some(m => m.owner === "you");   // one point is yours, or nothing is missing
  const owned = pr => yours(pr) ? null : first(pr);    // all the points are a session's or someone else's: the first, else null

  function calm(pr, s) {                               // a clean card with a gap in Review, Comments or Criteria is not "Nothing open"
    const gap = s.kind === "clean" && ((pr.ready || {}).missing || []).some(m => m.point >= 1 && m.point <= 3);
    return gap ? Object.assign({}, s, {word: "Not ready", colour: "amber", needs: yours(pr), rank: 0}) : s;
  }

  return {row, yours, owned, points, calm, ownLine};
})();
