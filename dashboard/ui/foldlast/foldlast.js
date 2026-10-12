// ---------- Escape folds the card opened last ----------
// The maintainer, 2026-10-12 (mockups/carets, column A): a PR's card opened by a click on its row folds again with
// Escape, the last opened first, while the focus is not in a field. Each row that opens a card says so (opened(key,
// fold)) and forgets one folded another way (folded(key)); fold() folds it and says whether it did (false: it is not
// on the page now, or is folded already: showing(selector) tells). One not on the page now (another tab, a folded
// band) stays, for when it shows again. escape(e): the page's Escape when nothing else closes, nor took it (a tip's
// Escape: e.defaultPrevented); true when a card folded.
const foldLast = (() => {
  const FIELD = "input, textarea, select, [contenteditable]:not([contenteditable=false])";
  let order = [];                                       // [{key, fold}], the last opened last

  const folded = key => { order = order.filter(o => o.key !== key); };
  const opened = (key, fold) => { folded(key); order.push({key, fold}); };
  const showing = selector => { const el = document.querySelector(selector); return !!el && el.getClientRects().length > 0; };

  function escape(e) {
    if (e.defaultPrevented || e.target && e.target.closest && e.target.closest(FIELD)) return false;
    const last = [...order].reverse().find(o => o.fold());
    if (last) folded(last.key);
    return !!last;
  }

  return {opened, folded, showing, escape};
})();
