// ---------- the dropdown (ui/dropdown/) opened under its control, one at a time: a picker (a button, [data-dd]: a word,
// a box or a menu) or a typed field (an input, [data-dd-list]). The control keeps the focus and says which row is lit
// (aria-activedescendant). A picker opens on a click, ↓ ↑ Enter or Space; typing narrows its list and lights the first
// row; Enter or Space picks, Backspace takes back a letter. A typed field opens as you type, or on ↓: its list narrows
// to what the field holds, and Enter picks only a row lit with ↓ ↑ (else it is the field's own Enter). Esc, Tab, a
// press outside, a scroll, a resize or its control drawn again close it; it follows its control when the page moves
// it. A pick sets the control's value and sends input, change and pick (detail: the choice) from it, as a person's
// edit does; a menu's pick always does, a row that is off never. On floatMenu's placing, keys and outside press ----------
const dropOpen = (() => {
  const {html, render} = htmPreact;
  const ID = "ddList";
  let open = null, host = null;                         // {control, said, at, all, shown}; the list's box, made at the first open
  const CONTROLS = "[data-dd], [data-dd-list]";
  const controlOf = e => e.target.closest && e.target.closest(CONTROLS);

  const typedField = control => control.matches("[data-dd-list]");
  const holds = control => !typedField(control) && !dropdown.menu(control);   // a choice in force: a word's, a box's
  // the page changed while the list is open: its control drawn again (a card's redraw) closes it, else it follows its
  // control (lines loaded above it moved it)
  const changed = new MutationObserver(() => { if (open) (open.control.isConnected ? place : close)(); });
  const anchor = control => control.closest(".wp") || control;   // a word's underline, else the field
  // the list's name: its control's aria-label, else its label's words but the control's own ("Severity")
  const label = control => control.getAttribute("aria-label") || [...control.labels || []]
    .map(tag => [...tag.childNodes].filter(node => !node.contains(control)).map(node => node.textContent).join("")).join(" ").trim();

  function place() {
    const list = host.firstElementChild, button = anchor(open.control);
    list.style.maxHeight = "";
    const {up, room, top, left} = floatMenu.side(list, button);
    list.style.maxHeight = `min(var(--dd-tall), ${Math.max(room, 0)}px)`;
    host.style.left = `${Math.max(floatMenu.EDGE, Math.min(left, innerWidth - floatMenu.EDGE - list.offsetWidth))}px`;
    host.style.top = `${up ? top - list.offsetHeight : top}px`;
  }

  function draw() {
    open.all = dropdown.listed(open.control);
    open.shown = dropdown.narrow(open.all, open.said);
    open.at = Math.min(open.at, open.shown.length - 1);   // fewer choices now: the light stays on the list
    const {control, said, at} = open;
    if (typedField(control) && !open.shown.length) return close();   // a typed field shows no "No match": its text stands
    render(html`<${dropdown.DropList} id=${ID} label=${label(control)} shown=${open.shown} at=${at}
      now=${holds(control) ? open.all[dropdown.chosenAt(control, open.all)] : null} said=${said} onPick=${pick}
      onHover=${i => { open.at = i; draw(); }}/>`, host);
    control.setAttribute("aria-expanded", "true"); control.setAttribute("aria-controls", ID);
    if (at >= 0) control.setAttribute("aria-activedescendant", `${ID}-${at}`); else control.removeAttribute("aria-activedescendant");
    place();
    const lit = host.querySelector(".at");
    if (lit) lit.scrollIntoView({block: "nearest"});
  }

  // at: the row to light, or "now" for the choice in force (a word or a box, nothing typed yet), else the first
  function show(control, said = "", at = "now") {
    if (!host) host = document.body.appendChild(Object.assign(document.createElement("div"), {className: "dd-host"}));
    if (open && open.control !== control) close();
    const lit = at !== "now" ? at : holds(control) ? Math.max(0, dropdown.chosenAt(control, dropdown.listed(control))) : 0;
    open = {control, said, at: lit};
    changed.observe(document.body, {childList: true, subtree: true});
    draw();
  }

  function close() {
    if (!open) return;
    const {control} = open;
    open = null;
    changed.disconnect();
    render(null, host);
    control.setAttribute("aria-expanded", "false");
    control.removeAttribute("aria-controls"); control.removeAttribute("aria-activedescendant");
  }

  function pick(choice) {
    if (choice.off) return;                             // "Switch to:": a row to read
    const {control, all} = open, at = all.indexOf(choice);
    close();
    if (!control.isConnected) return;                   // drawn again meanwhile
    if (typedField(control)) control.value = choice.value;
    else if (holds(control) && dropdown.chosenAt(control, all) === at) return;   // the one in force: nothing changed, as a native select
    else dropdown.choose(control, at);
    ["input", "change"].forEach(type => control.dispatchEvent(new Event(type, {bubbles: true})));
    control.dispatchEvent(new CustomEvent("pick", {bubbles: true, detail: choice}));
  }

  const stop = e => { e.preventDefault(); e.stopPropagation(); };
  const letter = e => e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey;

  // a key on a picker: it opens the list, moves its light, narrows it, picks; true: the key was the list's
  function pickerKey(e, control) {
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) show(control);
      else if (letter(e)) show(control, e.key, 0);
      else return false;
      return true;
    }
    const at = floatMenu.to(e.key, open.at, open.shown.length);
    if (at !== undefined) { open.at = at; draw(); }
    else if (e.key === "Enter" || e.key === " " && !open.said) { if (open.shown[open.at]) pick(open.shown[open.at]); else close(); }
    else if (e.key === "Backspace") { open.said = open.said.slice(0, -1); open.at = 0; draw(); }
    else if (letter(e)) { open.said += e.key; open.at = 0; draw(); }
    else return false;
    return true;
  }

  // a key in a typed field: ↓ opens its list, ↑ ↓ move the light, Enter picks a lit row; true: the key was the list's
  function typedKey(e, control) {
    if (!open) {
      if (e.key !== "ArrowDown") return false;
      show(control, control.value, 0);
      return true;
    }
    const at = e.key === "ArrowDown" || e.key === "ArrowUp" ? floatMenu.to(e.key, open.at, open.shown.length) : undefined;
    if (at !== undefined) { open.at = at; draw(); return true; }
    if (e.key !== "Enter") return false;
    if (open.shown[open.at]) { pick(open.shown[open.at]); return true; }
    close();                                            // the field's own Enter (add, save) goes on
    return false;
  }

  document.addEventListener("keydown", e => {           // first, so a key the list takes reaches nothing else
    const control = controlOf(e);
    if (!control || control.disabled || e.isComposing) return;
    if (open && open.control !== control) close();      // its control was drawn again (a redraw put the focus on the new one)
    if (open && open.control === control && (e.key === "Escape" || e.key === "Tab")) {
      if (e.key === "Escape") stop(e);                 // Esc closes the list, not the sheet under it
      return close();
    }
    if ((typedField(control) ? typedKey : pickerKey)(e, control)) stop(e);
  }, true);
  document.addEventListener("click", e => {
    const control = controlOf(e);
    if (!control || control.disabled) return;
    if (open && open.control === control && !typedField(control)) return close();
    control.focus({preventScroll: true});               // the app's WebKit gives a pressed button no focus; a scroll would close it
    show(control, typedField(control) ? control.value : "", typedField(control) ? -1 : "now");
  });
  document.addEventListener("input", e => {             // a person typing, not a pick or a page's own change
    if (e.isTrusted && e.target.matches && e.target.matches("[data-dd-list]")) show(e.target, e.target.value, -1);
  });
  document.addEventListener("focusout", e => { if (open && e.target === open.control) close(); });
  document.addEventListener("choices", e => { if (open && e.target === open.control) draw(); }, true);   // relabelled while open
  document.addEventListener("scroll", e => {           // what holds the control scrolled: the list would stay behind (not the typed text of a field, scrolling in itself)
    if (open && e.target !== open.control && (e.target === document || e.target.contains && e.target.contains(open.control))) close();
  }, true);
  addEventListener("resize", close);
  floatMenu.outside(e => { if (open && !host.contains(e.target) && !open.control.contains(e.target)) close(); });

  return {show, close, control: () => open && open.control};   // control(): the one whose list is open, else null
})();
