// ---------- a My tickets row's ⋯ menu: Start in my session, or Open terminal on the session it opened ----------
// bin/tickets/mysession.py writes its items; the row draws it at its right end on the Mac only (the session opens on
// the Mac, its terminal in the page). It looks and acts as a card's ⋯ (ui/cardbar/: its .cbmore, .cbmorebtn and
// .cbmenu): it floats over the rows under it and opens upward near the window's bottom (ui/floatmenu/); Escape, a
// press outside or Tab out of it closes it; the arrows move in it. One is open at a time, and stays open through the
// tab's redraws. A part of My tickets' plugin, fetched with ui/mytickets/ (dashboard/pages.py's LATER).
const ticketMenu = (() => {
  const {html, render, useState, useRef, useLayoutEffect} = htmPreact;
  let openKey = "", shut = null;                        // the row whose menu is open; what closes it

  floatMenu.outside((e, kind) => {                      // a press elsewhere closes it; an item's own click too, after it
    if (!shut) return;
    const inside = e.target.closest && e.target.closest(".tkmenu.open");
    if (!inside || kind === "click" && e.target.closest(".cbmenu button")) shut(false);
  });
  document.addEventListener("keydown", e => {           // before the page's Escape, which would close something else
    if (e.key !== "Escape" || !shut) return;
    e.preventDefault(); e.stopPropagation(); shut(true);
  }, true);

  // k: the row's key; items: [{label, act, narrow}] (narrow: only where the row hides that button, ui/mytickets/); onPick(act):
  // an item pressed
  function TicketMenu({k, items, onPick}) {
    const [, redraw] = useState(0), box = useRef(null), open = openKey === k;
    const set = on => { openKey = on ? k : ""; redraw(n => n + 1); };
    useLayoutEffect(() => () => { if (openKey === k) openKey = ""; }, []);   // gone with its row: never opens again by itself
    useLayoutEffect(() => {
      if (!open) return undefined;
      const button = box.current.querySelector(".cbmorebtn"), menu = box.current.querySelector(".cbmenu");
      menu.classList.toggle("up", floatMenu.upward(menu, button));
      const mine = back => { shut = null; set(false); if (back) button.focus({preventScroll: true}); };
      shut = mine;
      (menu.querySelector("button") || button).focus();  // the Mac app's view does not focus a clicked button
      return () => { if (shut === mine) shut = null; };
    }, [open]);
    const flip = () => { if (shut) shut(false); if (!open) set(true); };
    const keys = e => { if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); if (!open) set(true); } };
    // focus going to a parent of the menu (the Mac app's view focuses the row on a press, not the button) keeps it open; lower case
    // `onfocusout` so Preact listens for "focusout" in every engine (Chrome has no such property and would listen for "FocusOut")
    const away = e => { const to = e.relatedTarget; if (open && to && !box.current.contains(to) && !to.contains(box.current)) shut(false); };
    return html`<span class=${"cbmore tkmenu" + (open ? " open" : "")} ref=${box} onfocusout=${away}>
      <button type="button" class="cbmorebtn" aria-haspopup="menu" aria-expanded=${open ? "true" : "false"}
        aria-label=${"More for " + k} title=${"More: " + items.map(item => item.label).join(", ")} onClick=${flip}
        onKeyDown=${keys}>⋯</button>
      ${open && html`<div class="cbmenu" role="menu" onKeyDown=${e => floatMenu.step(e, [...e.currentTarget.querySelectorAll("button")])}>
        ${items.map(item => html`<button type="button" role="menuitem" key=${item.act} class=${item.narrow ? "tknarrow" : undefined} onClick=${() => onPick(item.act)}>${item.label}</button>`)}
      </div>`}
    </span>`;
  }

  const draw = (el, {k = "API-209", items = [], onPick = () => {}, open = false}) => {
    if (open) openKey = k;
    render(html`<${TicketMenu} k=${k} items=${items} onPick=${onPick}/>`, el);
  };
  return Object.assign(part("ticketmenu", {kind: "menu", note: "A My tickets row's ⋯ menu.",
    lacks: {hover: "None. Not checked.", disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "ticketmenu-frame", states: {
    normal: {items: [{label: "Start in my session", act: "mine"}]},
    "Start in my session, open": {k: "API-210", items: [{label: "Start in my session", act: "mine"}], open: true},
    "Open terminal, closed": {k: "API-205", items: [{label: "Open terminal", act: "term"}]},
  }}), {draw, TicketMenu});
})();
