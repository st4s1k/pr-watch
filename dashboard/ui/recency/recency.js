// ---------- every band newest first: by its PR's last activity (activeAt, dashboard/recency.py), unknown last ----------
const recency = (() => {
  const at = pr => Date.parse(pr.activeAt) || 0;
  const newer = (a, b) => at(b) - at(a);                // a sort of PRs, or its tie-break; stable: same time, same order
  return {newer, newestFirst: list => list.slice().sort(newer)};
})();
