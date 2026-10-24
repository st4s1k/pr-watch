// ---------- tipplace: a tooltip at the end of the page (position: fixed: no scrolling box cuts it), centred under its
// element (above where the window has no room), kept inside the window. ui/switchhelp/, ui/rulegrid/ ----------
const tipPlace = (tip, el, gap, edge) => {             // px: from the element, and from the window's edges
  const r = el.getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight;
  const below = r.bottom + gap + h <= innerHeight - edge || r.top - gap - h < edge;
  tip.style.left = Math.max(edge, Math.min(r.left + r.width / 2 - w / 2, innerWidth - w - edge)) + "px";
  tip.style.top = Math.max(edge, Math.min(below ? r.bottom + gap : r.top - gap - h, innerHeight - h - edge)) + "px";
};

// the delays of a tooltip that follows the pointer: 500 ms of rest to show it, at once when another follows within 300 ms
// of the last, 100 ms after the pointer leaves to hide it; ui/statemap/'s boxes and every [data-pop] below
const tipTimes = {WAIT: 500, LEAVE: 100, WARM: 300, GAP: 6};

// any element with data-pop="words" shows them in the app's tooltip (never a title attribute: the browser's tooltip is
// unstyled and placed by the system); hidden by a click, a key or Esc
(() => {
  const {WAIT, LEAVE, WARM, GAP} = tipTimes;
  let tip = null, on = null, wait = 0, gone = 0, last = 0;
  const hide = () => {
    clearTimeout(wait); clearTimeout(gone);
    if (tip && !tip.hidden) last = Date.now();
    on = null;
    if (tip) tip.hidden = true;
  };
  const show = el => {
    if (!tip) {
      tip = document.createElement("div");
      tip.className = "swtip"; tip.setAttribute("aria-hidden", "true");   // a screen reader hears the element's own words
      document.body.append(tip);
    }
    tip.textContent = el.dataset.pop; tip.hidden = false;
    tipPlace(tip, el, GAP, GAP);
  };
  document.addEventListener("mouseover", e => {
    const el = e.target.closest && e.target.closest("[data-pop]");
    if (el === on) return;
    clearTimeout(wait); clearTimeout(gone);
    on = el;
    if (!el) { gone = setTimeout(hide, LEAVE); return; }
    if (tip && !tip.hidden || Date.now() - last < WARM) show(el); else wait = setTimeout(() => show(el), WAIT);
  });
  document.addEventListener("click", hide, true);
  document.addEventListener("keydown", e => { if (e.key === "Escape") hide(); });
})();
