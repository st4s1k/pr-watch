// ---------- a PR card's controls on one line, under its title and fact lines ----------
// First its switches (a My PRs card's Auto-fix and Auto-push), then its main button (Review now, Go first, Stop,
// Approve) and Copy all as prompt as plain links, and ⋯ at the right end, a menu of the rare ones (Open or Reopen
// terminal, Export, End session); on Next's card (ui/nextround/) its count and Next › at the right. The menu floats over the card (its
// height stays) and opens upward near the window's bottom (ui/floatmenu/); Escape, a click outside or Tab out of it
// closes it; the arrows move in it. The cards are drawn again at every status read: the open menu stays open. The
// maintainer (2026-10-06): "buttons are all over the place", then (2026-10-07): "I'd like to see controls on top of
// the card". Its buttons keep their data-<name>: the page's bindButtons binds them.
const cardBar = (() => {
  let openKey = "";                                     // the card whose ⋯ menu is open, kept across the cards' redraws

  // the ⋯ and its menu of the rare buttons; "" with none. It sits in the bar, or at the right of a PR row's title (ui/prrow/)
  function menu(key, more) {
    const rare = more.filter(Boolean);
    return rare.length ? `<span class="cbmore tkmenu"><button class="cbmorebtn" data-cardmenu="${esc(key)}" aria-haspopup="menu"`
      + ` aria-expanded="false" aria-label="More for ${esc(key)}">⋯</button><div class="cbmenu" role="menu" hidden>${rare.join("")}</div></span>` : "";
  }

  function html(key, {left = "", main = "", more = [], round = ""}) {   // "" for a card with no control; round: Next's (ui/nextround/)
    const rare = menu(key, more);
    if (!left && !main && !rare && !round) return "";
    return `<div class="cardbar${round ? " inround" : ""}">${left ? `<span class="cbleft">${left}</span>` : ""}<span class="acts">${main}${rare}</span>`
      + `${round ? `<span class="cbround">${round}</span>` : ""}</div>`;
  }

  // the running card's meta line: facts (HTML, falsy ones left out) joined by dots
  function meta(facts) {
    const shown = facts.filter(Boolean);
    return shown.length ? `<div class="cmeta">${shown.join('<span class="dot" aria-hidden="true">·</span>')}</div>` : "";
  }

  const menuOf = button => button.parentElement.querySelector(".cbmenu");
  const items = menu => [...menu.querySelectorAll("button:not([disabled])")];
  const shown = () => openKey && document.querySelector(`[data-cardmenu="${CSS.escape(openKey)}"]`);
  function show(button) {                               // its card over the others (and not faded while grey)
    const menu = menuOf(button);
    menu.hidden = false; button.setAttribute("aria-expanded", "true"); button.closest(".card, .onerow").classList.add("cbopen");
    menu.classList.remove("up");
    menu.classList.toggle("up", floatMenu.upward(menu, button));
  }
  function open(button) {                               // the focus on its first item: the Mac app's view does not focus a clicked button
    close(false);
    openKey = button.dataset.cardmenu;
    show(button);
    (items(menuOf(button))[0] || button).focus();
  }
  function close(focusButton) {
    const button = shown();
    openKey = "";
    if (!button) return;
    menuOf(button).hidden = true; button.setAttribute("aria-expanded", "false"); button.closest(".card, .onerow").classList.remove("cbopen");
    if (focusButton) button.focus({preventScroll: true});
  }
  const visible = el => el && el.closest(".cbmenu[hidden]") ? el.closest(".cbmore").querySelector("[data-cardmenu]") : el;   // giveBack()'s

  function bind(root) {                                 // after the cards are drawn: each ⋯, and the menu that was open
    root.querySelectorAll("[data-cardmenu]").forEach(button => {
      const menu = menuOf(button), box = button.parentElement;
      menu.querySelectorAll("button").forEach(item => item.setAttribute("role", "menuitem"));
      button.title = "More: " + [...menu.querySelectorAll("button")].map(item => item.textContent.trim()).join(", ");
      button.onclick = () => openKey === button.dataset.cardmenu && !menu.hidden ? close(true) : open(button);
      button.onkeydown = e => { if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); open(button); } };
      menu.onkeydown = e => floatMenu.step(e, items(menu));
      box.onfocusout = e => { if (e.relatedTarget && !box.contains(e.relatedTarget)) close(false); };
    });
    const again = shown();
    if (again) show(again); else openKey = "";          // its card is gone: nothing open
  }

  document.addEventListener("keydown", e => {           // before the page's Escape, which would close something else
    if (e.key !== "Escape" || !shown()) return;
    e.preventDefault(); e.stopPropagation(); close(true);
  }, true);
  // an item, after its own click: ⋯ takes the focus a hidden item would drop, unless the item moved it (a terminal);
  // a press elsewhere: the focus goes where you pressed, the page does not scroll back
  floatMenu.outside((e, kind) => {
    const button = shown();
    if (!button) return;
    if (kind === "click" && e.target.closest(".cbmenu button")) close(menuOf(button).contains(document.activeElement));
    else if (!button.parentElement.contains(e.target)) close(false);
  });

  return {html, meta, menu, bind, visible};
})();
