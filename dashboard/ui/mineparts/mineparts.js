// ---------- My PRs: a card's named part, and the Review row's toggle ----------
// The maintainer (2026-10-09): "it is unclear where what starts, a bit of a jumble", then "your pick" to C2 + ›
// (~/.pr-watch-dev/mockups/specs/mycard-parts-accepted.png; mockups/cardparts). part() is a block under a small muted name ("In its window").
// prw draws the Review row (crates/features/cards/src/minereview.rs, templates/mine_review.html): "Review", the
// criteria's count that opens the review (summary, criteria, what it fixed, the facts, "Settled · N"), What it did ›
// (ui/cardsteps/) at the right. The open items, the waits, the branch and the merge are the Not ready fold's rows
// (ui/readyfold/). bind() is the toggle's press: prw keeps whether the review is open, so a restart and the phone
// show it as you left it. The page's esc.
const mineParts = (() => {
  const part = (name, body, kind = "") => `<div class="mpart"${kind && ` data-part="${kind}"`}><div class="mpname">${name}</div><div class="mpbody">${body}</div></div>`;   // a named part

  function bind(root) {                                 // a status read draws it again: prw gives the review as you left it
    root.querySelectorAll("button[data-mrfold]").forEach(button => button.onclick = () => {
      const body = button.closest(".mreview").querySelector(".mrbody"), open = body.hidden;
      body.hidden = !open; button.setAttribute("aria-expanded", String(open)); button.querySelector(".fcaret").classList.toggle("on", open);
      if (open) foldUi.bind(body);
      mineBand.fold(button.dataset.mrfold, open, "review");
    });
  }

  return {part, bind};
})();
