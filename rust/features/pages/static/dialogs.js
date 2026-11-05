// Settings' two questions. Undo last save lists what it changes back (the list is the server's, swapped into
// #undo-dialog) and asks with a red button. Leaving with a change asks "Save changes?" (Keep editing, Discard, Save),
// as the old page did (DECISIONS "Save is always in reach while there are changes"): a link of the sheet, or a search,
// that would drop what was typed waits for the answer. A change is a form that differs from the one the page drew.
(() => {
  const undo = document.getElementById("undo-dialog"), leave = document.getElementById("leave-dialog");
  const formOf = () => document.querySelector("main form[id^=form-]");
  const state = (form) => (form ? new URLSearchParams([...new FormData(form)].filter(([name]) => name !== "find")).toString() : "");
  let drawn = state(formOf());
  const dirty = () => state(formOf()) !== drawn;
  // a section drawn again (a save, an undo) is the new starting point
  document.addEventListener("htmx:afterSettle", () => { drawn = state(formOf()); });

  // ----- Undo last save
  if (undo) {
    document.addEventListener("htmx:afterSwap", (e) => {
      if (e.target === undo) undo.showModal();
      else if (undo.open && e.target.closest?.("main")) undo.close();
    });
    undo.addEventListener("click", (e) => { if (e.target === undo || e.target.closest("[data-close]")) undo.close(); });
  }

  // ----- Leaving with a change
  if (!leave) return;
  const buttons = (name) => leave.querySelector(name);
  let target = "";
  const ask = (href) => {
    target = href;
    buttons("[data-leave]").dataset.href = href;
    leave.showModal();
  };
  const go = () => { leave.close(); location.assign(target); };
  buttons("[data-keep]").addEventListener("click", () => leave.close());
  buttons("[data-leave]").addEventListener("click", go);
  buttons("[data-leave-save]").addEventListener("click", () => {
    const save = document.querySelector('main button[id^="save-"]');
    if (!save) return go();
    // Save is the sheet's own, with its checks: on its answer, a section with nothing wrong goes on, else it stays
    document.addEventListener("htmx:afterSettle", () => {
      if (!document.querySelector("main .field.bad, main .problems:not([hidden])")) go();
      else leave.close();
    }, { once: true });
    save.click();
  });
  document.addEventListener("click", (e) => {
    const link = e.target.closest?.("a[href]");
    if (!link || e.defaultPrevented || link.target === "_blank" || link.closest("dialog") || !dirty()) return;
    const href = link.getAttribute("href");
    if (!href || href.startsWith("#") || href.startsWith("javascript:")) return;
    e.preventDefault();
    ask(href);
  }, true);
  document.querySelector(".cfghead .search")?.addEventListener("submit", (e) => {
    if (!dirty()) return;
    e.preventDefault();
    const form = e.target, query = new URLSearchParams(new FormData(form)).toString();
    ask(`${form.getAttribute("action")}?${query}`);
  });
})();
