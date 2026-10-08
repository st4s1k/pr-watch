// ---------- a queued PR a free worker takes at once (bin/startsoon.py): no Go first, its row says "starting" ----------
const queueStart = (() => {
  const free = (state, queue) => { const bg = state.background || {};   // the workers of "prs" or "mine" no pass takes
    return ((bg.atOnce || {})[queue] || 1) - ((bg.runs || {})[queue] || []).length; };
  const soon = (state, q) => { const bg = state.background || {}, w = state.watcher || {};   // in the hours, not Manual
    return !!(q && q.place && !q.conflict && (bg.active || bg.asks) && !bg.failing && !w.off && Number(w.interval) !== 0
      && ((state.autoReview || {}).hours || {}).active !== false && q.place <= free(state, q.private ? "mine" : "prs")); };
  return {free, soon};
})();
