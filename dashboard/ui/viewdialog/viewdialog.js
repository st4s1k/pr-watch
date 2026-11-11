// ---------- viewdialog: the one big read-only dialog every viewer shares (a helper, no gallery part, as ui/floatmenu/) ----------
// The session's screen (ui/sessionview/) and the whole ticket (ui/ticketside/) open in it: the page's `.dialog` scrim dims the page, the
// card (`.sview`, ui/sessionview/sessionview.css) about 80% of the window wide and high; under 820 px a bottom sheet over the lower half
// (`body.viewsheet`), no dimming. ×, Escape and a press on the dim area close it, and focus goes back to the control that opened it.
// One dialog is open at a time: opening another closes the first.
const viewDialog = (() => {
  const SHEET = "(max-width: 820px)";
  let current = null;                                   // the open one: {veil, from, onClose}

  const sheet = () => window.matchMedia(SHEET).matches;

  // head: the card's header words, before its spacer and ×. The card touches no grid: the page's dialog and the gallery's figures take it
  function card(head) {
    const el = document.createElement("aside");
    el.className = "sview";
    el.innerHTML = `<div class="svhead">${head}<span class="svg"></span><button type="button" class="svx" aria-label="Close"><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8"/></svg></button></div>
      <div class="svscreen" aria-live="off"></div>`;
    el.querySelector(".svx").onclick = close;
    return el;
  }

  function made(id, build) {                            // the dialog, made once: the scrim (#id) and build()'s card in it
    let veil = document.getElementById(id);
    if (veil) return veil;
    veil = document.createElement("div");
    veil.id = id; veil.className = "dialog svveil";
    const el = build();
    el.setAttribute("role", "dialog"); el.setAttribute("aria-modal", "true");
    veil.append(el);
    veil.addEventListener("click", e => { if (e.target === veil) close(); });   // the dim area, not the dialog
    document.body.appendChild(veil);
    return veil;
  }

  function open(veil, from, onClose) {                  // onClose(): the viewer's own tidy-up when it closes
    if (current) close();
    current = {veil, from: from || null, onClose};
    veil.classList.add("open");
    document.body.classList.toggle("viewsheet", sheet());
    veil.querySelector(".svx").focus({preventScroll: true});
  }

  function close() {
    if (!current) return;
    const {veil, from, onClose} = current;
    current = null;
    if (onClose) onClose();
    veil.classList.remove("open");
    document.body.classList.remove("viewsheet");
    if (from && from.isConnected) from.focus({preventScroll: true});
  }

  window.addEventListener("keydown", e => {            // on the way up: a sheet or a dialog on top closes first
    if (e.key === "Escape" && current && !e.defaultPrevented) { e.preventDefault(); close(); }
  });
  window.matchMedia(SHEET).addEventListener("change", e => { if (current) document.body.classList.toggle("viewsheet", e.matches); });

  return {card, made, open, close};
})();
