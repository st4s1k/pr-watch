// ---------- what the page's floating menus share: the header's interval menu, a card's ⋯ (ui/cardbar/) ----------
// upward(): no room under its button, room above it; step(): the arrow keys move the focus between its items;
// outside(): a press anywhere, also a tap on a phone, which may send no click.
const floatMenu = (() => {
  const EDGE = 8;                                       // px kept free at the window's bottom

  const upward = (menu, button) => menu.getBoundingClientRect().bottom > innerHeight - EDGE
    && button.getBoundingClientRect().top > menu.getBoundingClientRect().height + 14;

  function step(e, items, keys = {}) {                  // ↑ ↓ (and keys' own: {ArrowRight: 1}) Home End; true: it moved
    const at = items.indexOf(document.activeElement), by = {ArrowDown: 1, ArrowUp: -1, ...keys}[e.key];
    const go = at < 0 ? undefined : e.key === "Home" ? 0 : e.key === "End" ? items.length - 1 : by === undefined ? undefined : at + by;
    if (go === undefined) return false;
    e.preventDefault(); items[(go + items.length) % items.length].focus();
    return true;
  }

  const outside = onPress => ["pointerdown", "click"].forEach(kind => document.addEventListener(kind, e => onPress(e, kind)));

  return {upward, step, outside};
})();
