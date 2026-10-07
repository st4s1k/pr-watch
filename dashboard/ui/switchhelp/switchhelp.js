// ---------- a "?" after each switch's name, on the dashboard and the panel: what it does on, off, its default ----------
// The words come with the page, one row per switch (bin/switchhelp.py, put in by dashboard/pages.py). Circle is the
// component, circle(id) the same markup for a part built from strings, attrs(id) what makes another element show
// them (My PRs' flow: a step's name, ui/mineflow/). One tooltip serves every circle, at the end of
// the page so no box clips it: hover, keyboard focus or a tap shows it, under the circle (above where the window has
// no room), kept inside the window; leaving, Escape, a scroll or a tap elsewhere hides it. A click on the circle
// never flips the switch it sits in. Settings keeps its own help line under each field and has no circle.
const switchHelp = (() => {
  const {html, render} = htmPreact;
  const WORDS = /*{{SWITCH_HELP}}*/{};                  // {id: {name, text}}
  const of = id => WORDS[id] || {name: id, text: ""};
  // title="" so the switch's own hover title does not show over the circle's
  const attrs = id => ({class: "swhelp", role: "button", tabindex: "0", title: "", "data-help": id,
    "aria-label": `${of(id).name}: ${of(id).text}`});

  function Circle({id}) {
    return html`<span ...${attrs(id)}>?</span>`;
  }
  const circle = id => `<span ${Object.entries(attrs(id)).map(([k, v]) => `${k}="${esc(v)}"`).join(" ")}>?</span>`;

  const EDGE = 6;                                       // px: from the circle, and from the window's edges
  let tip = null, at = null, pinned = false;            // at: the circle shown; pinned: by a tap or a click
  function show(c) {
    if (!tip) {
      tip = document.createElement("div");
      tip.className = "swtip"; tip.id = "swtip";
      tip.setAttribute("aria-hidden", "true");          // a screen reader hears the circle's own words
      document.body.append(tip);
    }
    if (c !== at) pinned = false;                       // another circle: its own, shown until it is left
    at = c; tip.textContent = of(c.dataset.help).text; tip.hidden = false;
    const r = c.getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight;
    const below = r.bottom + EDGE + h <= innerHeight - EDGE || r.top - EDGE - h < EDGE;
    tip.style.left = Math.max(EDGE, Math.min(r.left + r.width / 2 - w / 2, innerWidth - w - EDGE)) + "px";
    tip.style.top = (below ? r.bottom + EDGE : r.top - EDGE - h) + "px";
  }
  function hide() {
    at = null; pinned = false;
    if (tip) tip.hidden = true;
  }
  function pin(c) {                                     // a tap or a click: shows it until the next one; again hides
    if (pinned && at === c) hide();
    else { show(c); pinned = true; }
  }

  const circleOf = e => e.target instanceof Element ? e.target.closest(".swhelp") : null;
  document.addEventListener("mouseover", e => {
    const c = circleOf(e);
    if (c && c !== at) show(c);
    else if (!c && at && !pinned && !at.isConnected) hide();   // the page drew its part again under a still mouse
  });
  document.addEventListener("mouseout", e => {
    const c = circleOf(e);
    if (c && c === at && !pinned && !c.contains(e.relatedTarget)) hide();
  });
  document.addEventListener("focusin", e => { const c = circleOf(e); if (c && c !== at) show(c); });
  document.addEventListener("focusout", e => { if (circleOf(e) === at && at) hide(); });
  window.addEventListener("click", e => {               // first, so the switch's label, a row or a menu never gets it
    const c = circleOf(e);
    if (!c) { if (pinned) hide(); return; }
    e.preventDefault(); e.stopPropagation();
    pin(c);
  }, true);
  document.addEventListener("keydown", e => {
    const c = circleOf(e);
    if (c && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); pin(c); }
    else if (at && (e.key === "Escape" || !at.isConnected)) hide();   // gone: the page drew its part again
  });
  window.addEventListener("scroll", () => { if (at) hide(); }, true);

  // the gallery: a switch with its circle, and the tooltip's words as they show (drawn in place there)
  const draw = (el, {id, name, open}) => render(html`<label class="switch small"><input type="checkbox"
    aria-label=${name}/><span class="track"></span><span>${name}<${Circle} id=${id}/></span></label>${open
    && html`<div class="swtip swtip-shown">${of(id).text}</div>`}`, el);
  return Object.assign(part("switchhelp", {draw, frame: "switchhelp-frame", states: {
    "a switch": {id: "notifications", name: "Notifications"},
    "its words": {id: "pr_auto_fix", name: "Auto-fix", open: true},
    "the longest words": {id: "auto_review", name: "Automatic review", open: true},
  }}), {Circle, circle, attrs, text: id => of(id).text});
})();
