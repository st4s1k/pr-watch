// ---------- Update label: what the Update button and its hover say ----------
// Running sessions never hold an update (they go on calling the new prw): the button shows only when the update
// cannot install by itself, and the hover says why and when it tries again.
const updateJobs = (() => {
  // The Update button's hover while the automatic update waits (update.json's autoWait): why, and the next try;
  // when(iso) says a time as the page does
  function waitLine(u, when) {
    const w = u.autoWait;
    return w ? `Not installed by itself: ${w.why} \u00b7 next try ${when(w.next)}` : "";
  }

  // Whether the header shows Update: not while an update installs; with auto-update on, only when it cannot install
  // by itself (its last try waits, local changes or a diverged copy block it, or its last try failed)
  const buttonShows = u => u.behind > 0 && !u.installing && (!u.autoUpdate || !!u.autoWait
    || !!(u.dirty && u.dirty.length) || u.ahead > 0 || !!(u.autoResult && !u.autoResult.ok));

  return {waitLine, buttonShows};
})();
