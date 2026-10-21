// ---------- one row per PR in the Review queue: a job waiting behind that PR's row is a grey "Next:" line under it ----------
// fold(entries): entries are lineEntries()'s rows, running first; a later row of a PR that has an earlier row is
// dropped and named in the earlier row's `next`, in plain words ("failing checks investigation", "review again").
// A short pass (SHORT_PASSES) with no other row of its PR keeps its own row. The caller numbers what is left.
const queueFold = (() => {
  const key = e => `${e.pr.repo}#${e.pr.number}`;
  const NAMES = {conflict: "conflict suggestions", checks: "failing checks investigation"};   // a short pass's kind, in words
  const jobName = e => e.pr.shortKind ? NAMES[e.pr.shortKind] : "review again";
  const line = e => `Next: ${jobName(e)}, after this pass`;
  function fold(entries) {
    const host = {}, kept = [];
    entries.forEach(e => {
      const h = host[key(e)];
      if (h) { (h.next = h.next || []).push(line(e)); return; }
      host[key(e)] = e; kept.push(e);
    });
    return kept;
  }
  const html = e => (e.next || []).map(t => `<div class="when lwhy lnext">${esc(t)}</div>`).join("");
  const named = e => e.next ? Object.assign({}, e.pr, {foldNext: e.next}) : e.pr;   // the panel's row: its tooltip names them
  return {fold, html, named};
})();
