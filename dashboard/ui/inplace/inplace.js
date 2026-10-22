// ---------- a redraw updates the page in place ----------
// The maintainer, 2026-10-22: "I scroll and it changes the scroll instantly to other part of the view, I want my scroll
// to be mine and nothing else to affect it." Writing a box's innerHTML again made every node new, so each scroll box in
// a card went back to its top. put(box, html) draws the same markup into what is there: a child with the same id (or
// data-key, data-band) is kept, one whose markup did not change since it was drawn is not touched, a changed one is
// patched (its attributes, then its children). A node moves only when its order changed; one the new markup lacks goes.
// Nothing is kept by value: a node's state is its own (scroll, an opened details, a listener), and each part's bind()
// runs after every put, as it did after every write.
const inPlace = (() => {
  const drawn = new WeakMap();                          // element → the markup it was last drawn from (bind() adds classes since)
  const keyOf = el => el.nodeType === 1 && (el.id || el.dataset.key || el.dataset.band) || "";
  // Preact 10's render() keeps its tree on the container as __k (vendor/preact-htm.js): such a node is drawn by its
  // module's mount(), again, in place; the markup of a card leaves it empty
  const preacts = (m, n) => !!m.__k && !n.firstChild;
  const alike = (m, n) => m.nodeName === n.nodeName && (!m.__k || preacts(m, n));

  function match(olds, used, n) {                       // the old child that n is the new state of, or null
    const key = keyOf(n);
    const free = olds.filter(o => !used.has(o) && alike(o, n));
    const m = key ? free.find(o => keyOf(o) === key)
      : free.find(o => !keyOf(o) && o.className === n.className) || free.find(o => !keyOf(o) && !o.__k);
    return m || null;
  }

  function same(m, n) {                                 // nothing to do: n is what m was drawn from
    return n.nodeType === 1 ? drawn.get(m) === n.outerHTML : m.nodeValue === n.nodeValue;
  }

  function sync(m, n) {                                 // n's attributes on m, except on the field you are typing in
    if (m === document.activeElement && /^(INPUT|TEXTAREA|SELECT)$/.test(m.nodeName)) return;
    for (const a of [...m.attributes]) if (!n.hasAttribute(a.name)) m.removeAttribute(a.name);
    for (const a of n.attributes) if (m.getAttribute(a.name) !== a.value) m.setAttribute(a.name, a.value);
  }

  function patch(m, n) {
    if (n.nodeType !== 1) { m.nodeValue = n.nodeValue; return; }
    const markup = n.outerHTML;                         // before its children move out of n
    sync(m, n);
    if (!preacts(m, n)) children(m, n);
    drawn.set(m, markup);
  }

  function children(old, neu) {
    const olds = [...old.childNodes], used = new Set();
    const pairs = [...neu.childNodes].map(n => {
      const m = match(olds, used, n);
      if (m) used.add(m);
      return [n, m];
    });
    olds.filter(o => !used.has(o)).forEach(o => o.remove());
    pairs.forEach(([n, found], i) => {
      let m = found;
      if (m) same(m, n) || patch(m, n);
      else { m = n; if (n.nodeType === 1) drawn.set(n, n.outerHTML); }
      if (old.childNodes[i] !== m) old.insertBefore(m, old.childNodes[i] || null);   // a moved node loses its scroll: only when out of place
    });
  }

  function put(box, html) {
    const t = document.createElement("template");
    t.innerHTML = html;
    children(box, t.content);
  }

  return {put};
})();
