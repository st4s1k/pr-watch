// The setup page's own script: Copy code, Enter in the Add box presses Add, no Enter that submits, and what the desktop
// app asks before it closes the window. A setup run again asks first only when a tick or the switch changed and nothing
// is saved; a first run has no Cancel and goes on. The folds and the screens are htmx's.
(() => {
  const page = document.getElementById("page");
  const rerun = page.dataset.rerun === "1";
  const form = () => document.getElementById("first-run");
  // What Start watching would save: the ticked repos, each once and in one order (a search shows a ticked repo a second
  // time), and the switch.
  const picture = () => {
    if (!form()) return null;
    const fields = new FormData(form());
    return JSON.stringify([[...new Set(fields.getAll("repo"))].sort((a, b) => a.localeCompare(b)), fields.has("review")]);
  };
  let before = null;
  let held = null;
  let leaving = false;

  // A new form is a new screen: the ticks are counted from there. A part swapped into the form keeps the count.
  const seen = () => { if (form() && form() !== held) { held = form(); before = picture(); } };
  const changed = () => rerun && before !== null && form() !== null && picture() !== before;
  document.body.addEventListener("htmx:afterSettle", seen);
  seen();

  document.body.addEventListener("htmx:beforeRequest", (event) => {
    const word = event.detail.elt.dataset.busy;
    if (word) event.detail.elt.textContent = word;
  });
  document.addEventListener("submit", (event) => event.preventDefault());
  document.addEventListener("click", (event) => {
    const copy = event.target.closest("#copy-code");
    if (copy && navigator.clipboard) void navigator.clipboard.writeText(copy.dataset.code).then(() => { copy.textContent = "Copied"; });
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && event.target.id === "add") event.target.nextElementSibling.click();
  });

  const dialog = document.getElementById("leave");
  const ask = () => new Promise((resolve) => {
    const done = (go) => { dialog.close(); resolve(go); };
    document.getElementById("leave-stay").onclick = () => done(false);
    document.getElementById("leave-go").onclick = () => done(true);
    dialog.addEventListener("cancel", () => resolve(false), { once: true });
    dialog.showModal();
  });
  const leave = async () => {
    if (changed() && !(await ask())) return false;
    leaving = true;
    return true;
  };

  window.prwatchBeforeClose = () => (rerun ? leave() : Promise.resolve(true));
  addEventListener("beforeunload", (event) => { if (!leaving && changed()) { event.preventDefault(); event.returnValue = true; } });
  if (rerun) {
    const cancel = document.getElementById("cancel");
    cancel.addEventListener("click", async (event) => { event.preventDefault(); if (await leave()) location.href = cancel.href; });
    document.addEventListener("keydown", async (event) => {
      if (event.key === "Escape" && !dialog.open && !(event.target.type === "search" && event.target.value) && await leave()) location.href = cancel.href;
    });
  }
})();
