// ---------- tipplace: a tooltip at the end of the page (position: fixed: no scrolling box cuts it), centred under its
// element (above where the window has no room), kept inside the window. ui/switchhelp/, ui/rulegrid/ ----------
const tipPlace = (tip, el, gap, edge) => {             // px: from the element, and from the window's edges
  const r = el.getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight;
  const below = r.bottom + gap + h <= innerHeight - edge || r.top - gap - h < edge;
  tip.style.left = Math.max(edge, Math.min(r.left + r.width / 2 - w / 2, innerWidth - w - edge)) + "px";
  tip.style.top = Math.max(edge, Math.min(below ? r.bottom + gap : r.top - gap - h, innerHeight - h - edge)) + "px";
};
