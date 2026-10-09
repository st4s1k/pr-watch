// ---------- what the page's floating menus share: the header's interval menu, a card's ⋯ (ui/cardbar/), the dropdown
// (ui/dropdown/) ----------
// upward(): no room under its button, room above it; side(): where a list that scrolls opens, and its room; to(): the
// item the arrow keys move to; step(): they move the focus between its items; outside(): a press anywhere, also a tap
// on a phone, which may send no click.
const floatMenu = (() => {
  const EDGE = 8, GAP = 4;                              // px kept free at the window's edge; between a button and its list

  const upward = (menu, button) => menu.getBoundingClientRect().bottom > innerHeight - EDGE
    && button.getBoundingClientRect().top > menu.getBoundingClientRect().height + 14;

  // a list under its button, or above it when it does not fit under it and there is more room above: {up, room: the
  // px it may take there before it scrolls, top: its bottom edge when up, else its top edge; left}
  function side(menu, button) {
    const box = button.getBoundingClientRect(), below = innerHeight - EDGE - GAP - box.bottom, above = box.top - EDGE - GAP;
    const up = menu.getBoundingClientRect().height > below && above > below;
    return {up, room: Math.floor(up ? above : below), top: up ? box.top - GAP : box.bottom + GAP, left: box.left};
  }

  // the index ↑ ↓ (and keys' own: {ArrowRight: 1}) Home End move to among count items from at (-1: none yet, so ↓
  // the first and ↑ the last), round at the ends; undefined: not one of those keys
  function to(key, at, count, keys = {}) {
    const by = {ArrowDown: 1, ArrowUp: -1, ...keys}[key];
    const go = key === "Home" ? 0 : key === "End" ? count - 1 : by === undefined ? undefined : at < 0 ? (by > 0 ? 0 : count - 1) : at + by;
    return go === undefined || !count ? undefined : (go + count) % count;
  }

  function step(e, items, keys = {}) {                  // the focus moves as to() says; true: it moved
    const at = items.indexOf(document.activeElement), go = at < 0 ? undefined : to(e.key, at, items.length, keys);
    if (go === undefined) return false;
    e.preventDefault(); items[go].focus();
    return true;
  }

  const outside = onPress => ["pointerdown", "click"].forEach(kind => document.addEventListener(kind, e => onPress(e, kind)));

  return {EDGE, upward, side, to, step, outside};
})();
