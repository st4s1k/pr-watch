// ---------- the tour's tile: a stop on one of the menu-bar panel's tiles picks it, and yours comes back after ----------
// The maintainer (2026-10-09): "go, queue them" to the panel's own walk. A stop's tile (ui/tourmenubar/: tile) is
// picked while it shows, so its list is the one under the tiles; once the tour leaves the tiles (a stop without one,
// the menu of chapters, Done, Skip, Escape) the tile you had picked comes back. The page's panelPick, state and
// renderPanel, which draws the panel at once.
const tourTile = (() => {
  let yours = null;                                     // the tile you had picked; null: none taken

  function show(step) {                                 // the stop now shown; none: the tour left them all
    const want = step && step.tile || null;
    if (want && yours === null) yours = panelPick;
    const pick = want || yours;
    if (!want) yours = null;
    if (pick && pick !== panelPick) { panelPick = pick; if (state) renderPanel(); }
  }

  return {show};
})();
