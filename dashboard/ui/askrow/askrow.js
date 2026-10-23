// ---------- askrow: "Ask ›" on a row of a My PRs card (spec: dev/specs/card-redesign.md, "The side chat") ----------
// On a criterion of the opened Review and on a row of the Not ready fold. A click opens the card's ticket chat
// (ui/sidechat/) with that row quoted above the box: its head, its words. The button holds the row's id, head and words
// as data; one listener on the page does the rest. mark() gives the asked row a blue edge. The page's esc.
const askRow = (() => {
  const html = (id, head, words, cls = "") => `<button type="button" class="askrow ${cls}" data-askid="${esc(id)}" data-askhead="${esc(head)}" data-askwords="${esc(words)}">Ask ›</button>`;

  document.addEventListener("click", e => {             // Enter on a button clicks it: no key handler
    const btn = e.target.closest(".askrow");
    const chat = btn && btn.closest(".minecard") && btn.closest(".minecard").querySelector(".cbchat[data-chatkey]");
    if (!chat || typeof sideChat === "undefined") return;
    sideChat.ask(chat.dataset.chatkey, btn, {id: btn.dataset.askid, head: btn.dataset.askhead, words: btn.dataset.askwords});
  });

  function mark(root = document) {                      // the rows whose quote sits in a chat's box
    root.querySelectorAll(".asked").forEach(el => el.classList.remove("asked"));
    if (typeof sideChat === "undefined") return;
    for (const id of sideChat.quoted()) {
      root.querySelectorAll(`[data-askid="${CSS.escape(id)}"]`).forEach(btn => {
        const row = btn.closest(".acrow, .moitem");
        if (row) row.classList.add("asked");
      });
    }
  }

  return {html, mark};
})();
