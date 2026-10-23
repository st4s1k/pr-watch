// ---------- My PRs: a PR of yours as one row of the band, and its review's bar while one runs ----------
// Look A (mockups/redesign-rows): the row is ui/prrow/'s, the title with its number "#97 ↗" after it, its repo and size
// under it, the state's mark and words with what they wait for under them, the time. The mark follows the state's
// colour: amber needs you, red is yours to fix, blue is reviewing (amber while paused), the rest waits. A muted caret
// before the title (ui/caret/; the maintainer 2026-10-12: "carret lgtm") points right on a closed row, down on an opened
// one: a click anywhere on the row opens or folds it, and its button is the row itself, for the keys and a screen
// reader. While a review runs, Reviewing now's bar (ui/reviewrail/) is under the row, open or folded. The page's esc.
const mineRowUi = (() => {
  const MARKS = {amber: "you", red: "fix", blue: "run"};   // grey and green: it waits, a hollow ring
  const mark = s => s.mark || (s.kind === "reviewing" && s.colour !== "red" ? "run" : MARKS[s.colour] || "idle");   // paused: run, amber; a state may name its own (ui/cirunning/: chk)

  // s: the page's mineState(pr), its own line under its words (HTML) when it has one (ui/waitmark/); fact: the words
  // under the state's (HTML); call: needsYouUi.tag(pr); time: its HTML; ticket: {key, title, url} of a one-PR ticket's
  // card, its title and its key's link ("KEY ↗") in place of the PR's title
  function top(pr, s, {open, fact = "", call = "", time = "", ticket}) {
    const sep = ' <span class="msep">·</span> ';
    fact = open && s.shut ? "" : s.line || fact;      // shut: folded only
    const state = prRow.why(`<span class="state ${s.colour}"${s.title ? ` title="${esc(s.title)}"` : ""}>${s.word}</span>`)
      + (fact ? `<div class="mwhen">${fact}</div>` : "") + call;
    const jira = ticket ? `${sep}<a class="tglink" href="${esc(ticket.url)}" target="_blank" rel="noopener">${esc(ticket.key)} ↗</a>` : "";
    const named = ticket ? {title: `[${ticket.key}] ${ticket.title || pr.title}`} : {};
    const notes = `${jira}${sep}${pr.lines} lines${pr.draft ? `${sep}draft` : ""}${open && pr.head ? `${sep}pushed ${esc(pr.head.slice(0, 7))}` : ""}`;   // yours: no author
    return `<div class="top">${prRow.button(pr, open)}${prRow.html(Object.assign({}, pr, {author: ""}, named), {kind: mark(s), state, notes, time, lead: caretUi.html(open)})}</div>`;
  }

  // after each draw: a click on a row opens or folds its card, but on its links and buttons and while you select its
  // words; Enter or Space on its button keeps the focus there. toggle(key, open): the page's, it draws again; false
  // when the PR is gone. An opened card folds again with Escape, the last opened first (ui/foldlast/), the keys on
  // its row
  const focus = id => { const now = document.getElementById(id); if (now) now.querySelector(".caret").focus({preventScroll: true}); };
  function bind(root, toggle) {
    root.querySelectorAll(".minecard > .top").forEach(top => top.onclick = e => {
      if (e.target.closest("a, button:not(.caret)") || prRow.selecting(top)) return;
      const card = top.parentElement, key = card.dataset.key, id = card.id, open = !card.classList.contains("open");
      const keys = document.activeElement === top.querySelector(".caret");
      if (!toggle(key, open)) return;
      if (open) foldLast.opened(id, () => foldLast.showing(`#${CSS.escape(id)}.open`) && toggle(key, false) && (focus(id), true));
      else foldLast.folded(id);
      if (keys) focus(id);
    });
  }

  // stages: stageLine.stages() of a PR whose review runs; progress: its steps (pr.background.progress); level: "paused"
  // or "slow" (it may be asking you), its step amber and still, as Reviewing now's
  const rail = (stages, progress, level = "") => stages
    ? `<div class="minerail${level ? ` ${level}` : ""}">${reviewRail.html(stages, progress || {})}</div>` : "";

  // the words under the title, "<b>2 need you</b>", "1 reviewing", …: how many of shown ([{pr, s}]) are in each state
  // (s.kind, the ones that need you counted first and only there); none of a kind leaves its words out
  const COUNTS = [["reviewing", "reviewing"], ["queued", "queued"], ["basemoved", "base moved"], ["unreviewed", "not reviewed"],
    ["waiting", "waiting"], ["clean checks", "clean"]];
  function counts(shown) {
    const count = kinds => shown.filter(x => kinds ? !x.s.needs && kinds.split(" ").includes(x.s.kind) : x.s.needs).length;
    return [[count(""), "need you"], ...COUNTS.map(([kinds, word]) => [count(kinds), word])].filter(([n]) => n)
      .map(([n, word]) => word === "need you" ? `<b>${n} ${word}</b>` : `${n} ${word}`);
  }

  return {top, rail, bind, counts};
})();
