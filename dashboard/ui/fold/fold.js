// ---------- Fold: what a My PRs card folds, kept as you left it through a redraw (each status read draws again) ----------
// box(tag, cls, inner, key): a box cut to its first lines (its --fold-lines, else 12) with Show all under it, shown only
// when the cut hides something; opened, Show less, and folded again its finding's top stays in view (a finding's
// fix, a long reply). hidden(line, inner, key): one line ending in Show, what it hides under it (a reply's diff);
// shown inside a folded box, that box opens too. The page's esc.
const foldUi = (() => {
  const opened = new Set();                             // the boxes opened: "api#199 <head> f2", a reply's, a diff's
  const box = (tag, cls, inner, key) => `<${tag} class="${cls}${opened.has(key) ? "" : " fold"}" data-fold="${esc(key)}">${
    inner}</${tag}><button class="linkbtn fmore" aria-expanded="false" hidden>Show all</button>`;
  const hidden = (line, inner, key) => `<div class="unfold">${line} · <button class="linkbtn" data-unfold="${esc(key)}" aria-expanded="${
    opened.has(key)}">${opened.has(key) ? "Hide" : "Show"}</button></div><div class="unfolded"${opened.has(key) ? "" : " hidden"}>${inner}</div>`;

  function cuts(el) {                                   // measured folded, then drawn as it was: nothing paints between
    const open = !el.classList.contains("fold");
    el.classList.add("fold");
    const cut = el.scrollHeight > el.clientHeight + 1;
    el.classList.toggle("fold", !open);
    return cut;
  }
  function bindBox(el) {
    const more = el.nextElementSibling;
    if (!more || !more.classList.contains("fmore")) return;   // bound already, and not cut
    if (!el.getClientRects().length) { el.classList.remove("fold"); return; }   // not shown (a closed "earlier"): measured once it is
    if (!cuts(el)) { el.classList.remove("fold"); more.remove(); return; }
    const show = open => {
      el.classList.toggle("fold", !open); more.textContent = open ? "Show less" : "Show all"; more.setAttribute("aria-expanded", String(open));
    };
    show(opened.has(el.dataset.fold)); more.hidden = false;
    more.onclick = () => {
      const open = !opened.has(el.dataset.fold);
      open ? opened.add(el.dataset.fold) : opened.delete(el.dataset.fold);
      show(open);
      const finding = el.closest(".finding");           // folded again: the finding's top stays in view
      if (!open && finding && finding.getBoundingClientRect().top < 0) finding.scrollIntoView({block: "start"});
    };
  }
  const show = (button, open) => {                      // the line's Show or Hide and what it hides, as the page left them
    button.parentElement.nextElementSibling.hidden = !open;
    button.textContent = open ? "Hide" : "Show"; button.setAttribute("aria-expanded", String(open));
  };
  function bindHidden(button) {
    show(button, opened.has(button.dataset.unfold));     // prw draws it folded: the page knows what you opened
    button.onclick = () => {
      const key = button.dataset.unfold, open = !opened.has(key), outer = button.closest("[data-fold]");
      open ? opened.add(key) : opened.delete(key);
      show(button, open);
      if (!open || !outer || opened.has(outer.dataset.fold)) return;
      const more = outer.nextElementSibling;            // its box folded: Show all; not cut: drawn open after a redraw
      more && more.classList.contains("fmore") && !more.hidden ? more.click() : opened.add(outer.dataset.fold);
    };
  }
  const bind = root => {
    root.querySelectorAll("[data-fold]").forEach(bindBox);
    root.querySelectorAll("[data-unfold]").forEach(bindHidden);
  };
  return {box, hidden, bind};
})();
