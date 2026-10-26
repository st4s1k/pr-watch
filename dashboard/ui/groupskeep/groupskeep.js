// ---------- My PRs' groups between two reads: next(had, got, misses) gives {tickets, misses} to draw ----------
// A running story one answer leaves out stays (its start record may be mid-write); a second answer in a row without it
// removes it. A failed read (got null) changes nothing.
const groupsKeep = (() => {
  function next(had, got, misses) {
    if (!got || !got.tickets) return {tickets: had, misses};
    const tickets = Object.assign({}, got.tickets), lost = {};
    for (const [key, group] of Object.entries(had || {})) {
      if (key in tickets || !group.running || (misses[key] || 0) >= 1) continue;
      tickets[key] = group; lost[key] = (misses[key] || 0) + 1;
    }
    return {tickets, misses: lost};
  }
  return {next};
})();
