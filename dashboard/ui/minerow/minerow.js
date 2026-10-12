// ---------- My PRs: a PR of yours as one row of the band, and its review's bar while one runs ----------
// Look A (mockups/redesign-rows): the row is ui/prrow/'s, the title with its repo, number and size under it, the
// state's mark and words with what they wait for under them, the time. The mark follows the state's colour: amber
// needs you, red is yours to fix, blue is reviewing (amber while paused), the rest waits. No coloured edge. A muted ›
// before the title (mockups/cardparts, the maintainer 2026-10-09: "your pick" to C2 + ›) points right on a closed
// row, down on an opened one: a click on the row opens or folds it, and its button is the row itself, for the keys
// and a screen reader. While a review runs, Reviewing now's bar (ui/reviewrail/) is under the row, open or folded.
// The page's esc.
const mineRowUi = (() => {
  const MARKS = {amber: "you", red: "fix", blue: "run"};   // grey and green: it waits, a hollow ring
  const CARET = '<span class="mcar" aria-hidden="true"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor"'
    + ' stroke-width="2"><path d="M6 3.5 10.5 8 6 12.5"/></svg></span>';   // turned down by the card's "open" (minerow.css)
  const mark = s => s.mark || (s.kind === "reviewing" && s.colour !== "red" ? "run" : MARKS[s.colour] || "idle");   // paused: run, amber; a state may name its own (ui/cirunning/: chk)

  // s: the page's mineState(pr), its own line under its words (HTML) when it has one (ui/waitmark/); fact: the words
  // under the state's (HTML); call: needsYouUi.tag(pr); time: its HTML
  function top(pr, s, {open, fact = "", call = "", time = ""}) {
    const verb = open ? "Fold" : "Open", sep = ' <span class="msep">·</span> ';
    fact = s.line || fact;
    const state = prRow.why(`<span class="state ${s.colour}"${s.title ? ` title="${esc(s.title)}"` : ""}>${s.word}</span>`)
      + (fact ? `<div class="mwhen">${fact}</div>` : "") + call;
    const notes = `${sep}${pr.lines} lines${pr.draft ? `${sep}draft` : ""}`;   // yours: no author
    return `<div class="top"><button class="caret" aria-expanded="${open}" aria-label="${verb} ${esc(pr.repo)} #${pr.number}"`
      + ` title="${verb} this card"></button>${prRow.html(Object.assign({}, pr, {author: ""}), {kind: mark(s), state, notes, time, lead: CARET})}</div>`;
  }

  // stages: stageLine.stages() of a PR whose review runs; progress: its steps (pr.background.progress); level: "paused"
  // or "slow" (it may be asking you), its step amber and still, as Reviewing now's
  const rail = (stages, progress, level = "") => stages
    ? `<div class="minerail${level ? ` ${level}` : ""}">${reviewRail.html(stages, progress || {})}</div>` : "";

  return {top, rail};
})();
