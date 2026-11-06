// Settings › Repos & rules › Effective settings: hovering or focusing a cell lights it up and names the rule that decided
// and the one it beat (ui/rulegrid/). The box sits under the cell, or over it where there is no room under; leaving, a
// scroll or Esc hides it. A focus shows it a moment later, after the scroll that brought the cell into view.
(() => {
  const GAP = 6, EDGE = 8;
  let box = null, at = null;
  const hide = () => {
    if (box) box.hidden = true;
    if (at) { at.classList.remove("hov"); at.removeAttribute("aria-describedby"); at = null; }
  };
  const show = (cell) => {
    hide();
    if (!box) {
      box = document.createElement("div");
      box.className = "rgtip";
      box.id = "ruleGridTip";
      box.setAttribute("role", "tooltip");
      document.body.append(box);
    }
    const { what, where, decided, over } = cell.dataset;
    box.replaceChildren();
    const head = document.createElement("b");
    head.textContent = what;
    box.append(head, ` ${where}`, document.createElement("br"), decided);
    if (over) {
      const beaten = document.createElement("span");
      beaten.textContent = over;
      box.append(document.createElement("br"), beaten);
    }
    box.hidden = false;
    const there = cell.getBoundingClientRect(), tall = box.offsetHeight;
    const under = there.bottom + GAP + tall <= innerHeight - EDGE || there.top - GAP - tall < EDGE;
    box.style.top = `${under ? there.bottom + GAP : there.top - GAP - tall}px`;
    box.style.left = `${Math.max(EDGE, Math.min(there.left, innerWidth - EDGE - box.offsetWidth))}px`;
    at = cell;
    cell.classList.add("hov");
    cell.setAttribute("aria-describedby", box.id);
  };
  const cellOf = (e) => e.target.closest?.("#effective-grid td.c");
  document.addEventListener("mouseover", (e) => { const cell = cellOf(e); if (cell && cell !== at) show(cell); });
  document.addEventListener("focusin", (e) => { const cell = cellOf(e); if (cell) setTimeout(() => { if (document.activeElement === cell && cell !== at) show(cell); }, 16); });
  const leave = (e) => { const cell = cellOf(e); if (cell && !cell.contains(e.relatedTarget)) hide(); };
  document.addEventListener("mouseout", leave);
  document.addEventListener("focusout", leave);
  addEventListener("scroll", hide, true);
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") hide(); });
  document.addEventListener("htmx:afterSwap", hide);
})();
