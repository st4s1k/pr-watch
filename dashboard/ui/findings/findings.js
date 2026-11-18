// ---------- My PRs: a private review's findings on its card, critical first ----------
// An opened card's Not ready fold lists each as a row (ui/mineopen/: its severity, title and where); prw draws what a
// finding opens to, open or settled (crates/features/cards/src/mineopens.rs, drawn by templates/mine_body.html): what is
// wrong in full and where its debate stands, its owner, its newest 3 replies, then one row (where, Send to my session,
// its mark, Copy as prompt) and the fix behind a blue › with words; a settled one: what it found, how it was settled
// (green when fixed), where, its replies behind a fold. prw draws the Review part's fold too (templates/
// mine_review.html): the summary, the ticket's criteria and what the head fixed, per file. This part keeps what the page
// still reads of a finding: the order (critical first), a call, the open count, the mark's effect, Copy as prompt's
// text, side() (a teammate's row, ui/teamcomments/) and the fold of a long fix, measured when opened (bind(): prw keeps
// each fold, data-mine-part). The page's esc.
const findingsUi = (() => {
  const critical = f => f.severity === "critical";
  const ordered = all => [...all.filter(critical), ...all.filter(f => !critical(f))];   // critical first, else as found
  const settleOf = (pr, f) => ((pr.settle || {}).findings || {})[f.id];   // bin/settle/words.py line()
  const isCall = (pr, f) => (settleOf(pr, f) || {}).kind === "call";   // gone to you: its row starts open, under You
  const settles = value => !!value && !value.startsWith("pick:");   // a mark; a pick of a fix keeps the finding open
  const fallbackText = f => f.fallback ? `\n\nFallback, which leaves open ${f.stays || ""}:\n${f.fallback.trimEnd()}` : "";   // Copy as prompt's

  // a teammate's comment's row (the UI kit's): where and Send at the left, its menu and Copy at the right
  const side = (where, send, menu, copy) => `<div class="fside">${where}${send}<span class="fend">${menu}${copy}</span></div>`;

  const left = pr => (pr.review.findings || []).filter(f => !f.mark).length;   // the open ones

  function bind(root) {                                 // after the cards are drawn: an opened fold's long fix is measured and cut
    root.querySelectorAll("details[data-ffold]").forEach(d => d.ontoggle = () => { if (d.open) foldUi.bind(d); });
  }

  return {side, ordered, isCall, left, bind, settles, fallbackText};
})();
