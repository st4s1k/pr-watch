// ---------- the tour's card: beside what it lights, in the window; on a side too short, its words scroll ----------
const tourSpot = (() => {
  const GAP = 10, EDGE = 8, LEAST = 80;                 // px: from the lit box, from the window's edge; the words a cut keeps
  // lit {left, top, bottom}, card {width, height, words} (whole heights), view {width, height} → {left, top, words, whole}:
  // words, the most its words may take (null: all); whole false: no side holds it all (cut, or over it when a cut won't do)
  function spot(lit, card, view) {
    const left = Math.max(EDGE, Math.min(lit.left, view.width - card.width - EDGE));
    const below = Math.max(EDGE, Math.min(lit.bottom, view.height) + GAP), above = Math.min(Math.max(lit.top, 0), view.height) - GAP;
    const roomBelow = view.height - EDGE - below, roomAbove = above - EDGE;
    if (card.height <= roomBelow) return {left, top: below, words: null, whole: true};
    if (card.height <= roomAbove) return {left, top: above - card.height, words: null, whole: true};
    const room = Math.max(roomBelow, roomAbove), words = card.words - (card.height - room);
    if (words < LEAST) return {left, top: Math.max(EDGE, view.height - card.height - EDGE), words: null, whole: false};
    return {left, top: roomBelow >= roomAbove ? below : EDGE, words, whole: false};
  }
  const under = (lit, card) => lit.bottom + GAP + card.height + EDGE;   // the view's height that holds it whole below
  return {spot, under};
})();
