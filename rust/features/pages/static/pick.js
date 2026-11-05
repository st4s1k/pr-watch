// A choice list of our own, never the system's (DECISIONS "One dropdown of our own"; the maintainer, 2026-10-09: "this
// way we have more control and don't rely on macos"; 2026-11-05: "dropdown pickers with an underline, without the
// background"). Every <select> of the page stays in the form as the value that is sent, hidden; beside it stands the
// word (ui/wordpick/'s `.wp`: the value as text with a dotted underline and a small caret) and, on a press, the list
// (ui/dropdown/'s `.dd`). The keys are the old dropdown's: ↓ ↑ Enter or Space open it; ↓ ↑ Home End move the light;
// typing narrows it ("No match for ..."), Backspace takes a letter back; Enter or Space picks; Esc, Tab, a press outside,
// a scroll or a resize close it. A pick sets the select and sends input and change from it, as a person's edit does.
// A select drawn again (a swap) gets its word again. `prw:sync` on a select shows its value again.
// A field you type in (an input with data-list: the id of a <datalist>) gets the same list of the datalist's values: it
// opens as you type or on ↓, narrows to what it holds, and Enter picks only a row lit with ↓ ↑ (else Enter is the
// field's own); a pick sets its value and sends input, change and pick.
(() => {
  const EDGE = 8, GAP = 4, ID = "ddList";
  let open = null, host = null, picking = false;        // open: {control, said, at, shown}

  const typed = (control) => control.tagName === "INPUT";
  const rows = (holder) => typed(holder)
    ? [...(document.getElementById(holder.dataset.list)?.options ?? [])].map((o, index) => ({ index, text: o.value, title: "", off: false }))
    : [...holder.options].filter((o) => !o.hidden).map((o) => ({ index: o.index, text: o.textContent, title: o.title, off: o.disabled }));
  const narrow = (all, said) => (said.trim() ? all.filter((r) => r.text.toLowerCase().includes(said.trim().toLowerCase())) : all);
  const make = (tag, className) => Object.assign(document.createElement(tag), { className });
  const wordOf = (control) => control.closest(".wp") || control;
  // what a press or a key is on: the word's button, which stands for the select before its word, or a typed field
  const controlOf = (e) => e.target.closest?.("button[data-dd], input[data-list]");
  const valueHolder = (control) => (typed(control) ? control : control.closest(".wp").previousElementSibling);

  const show = (select) => {
    const wp = select.nextElementSibling;
    if (!wp?.classList.contains("wp")) return;
    const button = wp.firstElementChild;
    button.textContent = select.selectedOptions[0]?.textContent ?? "";
    button.disabled = select.disabled;
    wp.classList.toggle("dflt", "dflt" in select.dataset && select.value === "");
    wp.classList.toggle("off", select.disabled);
  };

  const enhance = (select) => {
    if (select.dataset.pick || select.closest("template")) return;
    select.dataset.pick = "1";
    select.hidden = true;
    const wp = make("span", "wp"), button = make("button", "wp-w");
    button.type = "button";
    button.setAttribute("data-dd", "");
    button.setAttribute("role", "combobox");
    button.setAttribute("aria-haspopup", "listbox");
    button.setAttribute("aria-expanded", "false");
    button.tabIndex = 0;
    if (select.id) { button.id = select.id; select.removeAttribute("id"); }
    for (const name of ["aria-label", "aria-describedby"]) if (select.hasAttribute(name)) button.setAttribute(name, select.getAttribute(name));
    wp.append(button);
    select.after(wp);
    show(select);
  };
  const scan = (root) => root.querySelectorAll?.("select:not([data-pick])").forEach(enhance);

  const place = () => {
    const list = host.firstElementChild, box = wordOf(open.control).getBoundingClientRect();
    list.style.maxHeight = "";
    const below = innerHeight - EDGE - GAP - box.bottom, above = box.top - EDGE - GAP;
    const up = list.getBoundingClientRect().height > below && above > below;
    list.style.maxHeight = `min(var(--dd-tall), ${Math.max(Math.floor(up ? above : below), 0)}px)`;
    host.style.left = `${Math.max(EDGE, Math.min(box.left, innerWidth - EDGE - list.offsetWidth))}px`;
    host.style.top = `${up ? box.top - GAP - list.offsetHeight : box.bottom + GAP}px`;
  };

  const draw = () => {
    const { control, said } = open, holder = valueHolder(control);
    open.shown = narrow(rows(holder), said);
    open.at = Math.min(open.at, open.shown.length - 1);
    if (typed(control) && !open.shown.length) return close();   // a typed field shows no "No match": its text stands
    const list = make("div", "dd");
    list.id = ID;
    list.setAttribute("role", "listbox");
    list.setAttribute("aria-label", control.getAttribute("aria-label") || holder.labels?.[0]?.textContent || "");
    list.addEventListener("mousedown", (e) => e.preventDefault());
    if (!open.shown.length) {
      const none = make("div", "dd-none");
      none.textContent = `No match for “${said}”`;
      list.append(none);
    }
    open.shown.forEach((row, i) => {
      const item = make("div", [i === open.at ? "at" : "", !typed(control) && row.index === holder.selectedIndex ? "now" : "", row.off ? "off" : ""].filter(Boolean).join(" "));
      item.setAttribute("role", "option");
      item.id = `${ID}-${i}`;
      item.setAttribute("aria-selected", i === open.at ? "true" : "false");
      item.textContent = row.text;
      if (row.title) item.title = row.title;
      item.addEventListener("click", () => pick(row));
      item.addEventListener("mousemove", () => { if (i !== open.at) { open.at = i; draw(); } });
      list.append(item);
    });
    host.replaceChildren(list);
    control.setAttribute("aria-expanded", "true");
    control.setAttribute("aria-controls", ID);
    if (open.at >= 0) control.setAttribute("aria-activedescendant", `${ID}-${open.at}`); else control.removeAttribute("aria-activedescendant");
    place();
    list.querySelector(".at")?.scrollIntoView({ block: "nearest" });
  };

  function close() {
    if (!open) return;
    const { control } = open;
    open = null;
    host.replaceChildren();
    control.setAttribute("aria-expanded", "false");
    control.removeAttribute("aria-controls");
    control.removeAttribute("aria-activedescendant");
  }

  // at: the row to light, or "now" for the choice in force (a word, nothing typed yet)
  const start = (control, said = "", at = "now") => {
    if (!host) host = document.body.appendChild(make("div", "dd-host"));
    if (open && open.control !== control) close();
    const holder = valueHolder(control);
    const lit = at === "now" ? Math.max(0, rows(holder).findIndex((r) => r.index === holder.selectedIndex)) : at;
    open = { control, said, at: lit, shown: [] };
    draw();
  };

  const pick = (row) => {
    if (row.off) return;
    const { control } = open, holder = valueHolder(control);
    close();
    control.focus({ preventScroll: true });
    if (!typed(control) && holder.selectedIndex === row.index) return;
    picking = true;
    if (typed(control)) holder.value = row.text;
    else { holder.selectedIndex = row.index; show(holder); }
    for (const type of ["input", "change"]) holder.dispatchEvent(new Event(type, { bubbles: true }));
    if (typed(control)) holder.dispatchEvent(new CustomEvent("pick", { bubbles: true, detail: row }));
    picking = false;
  };

  const to = (key, at, count) => {                       // ↓ ↑ Home End, round at the ends
    const go = key === "Home" ? 0 : key === "End" ? count - 1 : key === "ArrowDown" ? at + 1 : key === "ArrowUp" ? at - 1 : undefined;
    return go === undefined || !count ? undefined : (go + count) % count;
  };
  const letter = (e) => e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey;

  document.addEventListener("keydown", (e) => {
    const control = controlOf(e);
    if (!control || control.disabled || e.isComposing) return;
    if (open && open.control !== control) close();
    const stop = () => { e.preventDefault(); e.stopPropagation(); };
    if (typed(control)) {                                // a field: the list opens on ↓, the text is its own
      if (!open) { if (e.key === "ArrowDown") { stop(); start(control, control.value, 0); } return; }
      if (e.key === "Escape") { stop(); return close(); }
      if (e.key === "Tab") return close();
      const at = e.key === "ArrowDown" || e.key === "ArrowUp" ? to(e.key, open.at, open.shown.length) : undefined;
      if (at !== undefined) { stop(); open.at = at; draw(); }
      else if (e.key === "Enter") { if (open.shown[open.at]) { stop(); pick(open.shown[open.at]); } else close(); }
      return;
    }
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) { stop(); start(control); }
      else if (letter(e)) { stop(); start(control, e.key, 0); }
      return;
    }
    if (e.key === "Escape") { stop(); return close(); }
    if (e.key === "Tab") return close();
    const at = to(e.key, open.at, open.shown.length);
    if (at !== undefined) { stop(); open.at = at; draw(); }
    else if (e.key === "Enter" || (e.key === " " && !open.said)) { stop(); open.shown[open.at] ? pick(open.shown[open.at]) : close(); }
    else if (e.key === "Backspace") { stop(); open.said = open.said.slice(0, -1); open.at = 0; draw(); }
    else if (letter(e)) { stop(); open.said += e.key; open.at = 0; draw(); }
  }, true);
  document.addEventListener("click", (e) => {
    const control = controlOf(e);
    if (!control || control.disabled || typed(control)) return;
    if (open?.control === control) return close();
    control.focus({ preventScroll: true });
    start(control);
  });
  document.addEventListener("input", (e) => {            // typing in a field: its list narrows to what it holds, lit on none
    if (!picking && e.target.matches?.("input[data-list]")) start(e.target, e.target.value, -1);
  });
  document.addEventListener("focusout", (e) => { if (open && e.target === open.control) close(); });
  document.addEventListener("change", (e) => { if (e.target.matches?.("select[data-pick]")) show(e.target); }, true);
  document.addEventListener("prw:sync", (e) => { if (e.target.matches?.("select[data-pick]")) { show(e.target); if (open && valueHolder(open.control) === e.target) draw(); } });
  document.addEventListener("scroll", (e) => { if (open && (e.target === document || e.target.contains?.(open.control))) close(); }, true);
  addEventListener("resize", close);
  ["pointerdown", "click"].forEach((kind) => document.addEventListener(kind, (e) => { if (open && !host.contains(e.target) && !wordOf(open.control).contains(e.target)) close(); }));

  new MutationObserver((changes) => {
    for (const change of changes) {
      if (change.type === "attributes") { if (change.target.matches("select[data-pick]")) show(change.target); continue; }
      change.addedNodes.forEach((node) => { if (node.nodeType === 1) { if (node.matches("select")) enhance(node); scan(node); } });
    }
  }).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled"] });
  scan(document);
})();
