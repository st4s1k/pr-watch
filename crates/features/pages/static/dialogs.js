// Settings' questions. Undo last save lists what it changes back (the list is the server's, swapped into
// #undo-dialog) and asks with a red button. A request that cannot be taken back (an hx-confirm: Remove an instruction,
// Delete a preset) asks in #ask-dialog in place of the system's confirm, and Uninstall PR Watch in #uninstall-dialog (the
// maintainer, 2026-11-06: "all dangerous actions should have a confirmation dialog"). Cancel is focused, the button is red.
// Leaving with a change asks "Save changes?" (Keep editing, Discard, Save),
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

  // ----- A question before a request: the title is the button's hx-confirm, its sub and red button's words data-ask-sub and data-ask-yes
  const sure = document.getElementById("ask-dialog");
  let pending = null;
  document.addEventListener("htmx:confirm", (e) => {
    if (!e.detail.question || !sure) return;
    e.preventDefault();
    const from = e.detail.elt.dataset;
    sure.querySelector(".dtitle").textContent = e.detail.question;
    sure.querySelector(".dsub").textContent = from.askSub || "";
    sure.querySelector("[data-ask-yes]").textContent = from.askYes || "Yes";
    pending = () => e.detail.issueRequest(true);
    sure.showModal();
  });
  sure?.querySelector("[data-ask-yes]").addEventListener("click", () => { const run = pending; pending = null; sure.close(); run?.(); });
  // Cancel and the backdrop close a question (Escape does by itself); Uninstall PR Watch opens its own
  const uninstall = document.getElementById("uninstall-dialog");
  document.getElementById("cfgUninstall")?.addEventListener("click", () => uninstall?.showModal());
  for (const d of [sure, uninstall]) {
    d?.addEventListener("click", (e) => { if (e.target === d || e.target.closest("[data-ask-no], [data-close]")) d.close(); });
  }
  sure?.addEventListener("close", () => { pending = null; });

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
    // Save asks its own question first (Auto-merge turned on): that one takes over, and the page stays
    if (save.hasAttribute("hx-confirm")) { leave.close(); save.click(); return; }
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
