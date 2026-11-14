// A "?" tooltip (`Templates::tip` in `src/templates.rs`): the circle's own :hover and :focus show it, as long as the pointer is on the circle or
// its tooltip. This places it (fixed, so no scrolling box cuts it: under the circle, above where the window has no
// room, kept inside the window) and opens it on a tap, which a phone has no hover for; Escape or a tap elsewhere
// closes it.
(() => {
  const GAP = 4, EDGE = 6;                              // px: from the circle, and from the window's edges
  const circleOf = e => e.target instanceof Element ? e.target.closest(".swhelp") : null;
  const place = circle => {
    const tip = circle.querySelector(".tip");
    if (!tip) return;
    const r = circle.getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight;
    const below = r.bottom + GAP + h <= innerHeight - EDGE || r.top - GAP - h < EDGE;
    tip.classList.toggle("up", !below);
    tip.style.left = Math.max(EDGE, Math.min(r.left + r.width / 2 - w / 2, innerWidth - w - EDGE)) + "px";
    tip.style.top = Math.max(EDGE, Math.min(below ? r.bottom + GAP : r.top - GAP - h, innerHeight - h - EDGE)) + "px";
  };
  const close = except => document.querySelectorAll(".swhelp.open").forEach(c => { if (c !== except) c.classList.remove("open"); });
  document.addEventListener("mouseover", e => { const c = circleOf(e); if (c) place(c); });
  document.addEventListener("focusin", e => { const c = circleOf(e); if (c) place(c); });
  document.addEventListener("click", e => {
    const c = circleOf(e);
    if (e.target instanceof Element && e.target.closest(".more")) return;   // the link goes where it says
    close(c);
    if (!c) return;
    e.preventDefault();
    c.classList.toggle("open");
    place(c);
  }, true);
  document.addEventListener("keydown", e => {
    if (e.key === "Escape") close(null);
    const c = circleOf(e);
    if (c && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); c.classList.toggle("open"); place(c); }
  });
  addEventListener("scroll", () => document.querySelectorAll(".swhelp:hover, .swhelp.open").forEach(place), true);
})();
