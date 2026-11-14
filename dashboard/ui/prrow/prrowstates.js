// ---------- the gallery's PR row (ui/prrow/prrow.js): the tour's PR, drawn as a band shows it, only the gallery loads it ----------
// A band's PR is the card's row (prRow.row) closed to one line (prRow.line) or opened (prRow.opened), as index.html's
// cardOf builds it, with its pills and bar (lockHtml's lockbox while a review runs). The PR is the tour's (tourPr()), which the page's scripts define before this file, so it sits apart
// from prrow.js. crates/features/serve/src/files.rs's LATER lists this file apart, so the page itself never carries it.
(() => {
  const pr = (turn, more) => Object.assign(tourPr(), {turn}, more);
  const bar = () => cardBar.html("payments#123", {main: '<button class="linkbtn revnow">Review now</button>'});
  // the pills and the bar of cardOf's body, from the same parts; nothing under the row when s.bare
  const body = (p, s) => {
    const pills = checkPills.html(p, pill, false);
    if (p.changesRequested) pills.unshift(pill("", "Changes requested", "cross", p.changesUrl, "The change request, on GitHub"));
    return pills.length ? `<div class="pills">${pills.join("")}</div>` : "";
  };
  // a running PR sits in a lockbox, its tone the lock's age (index.html's lockHtml)
  const lockOf = (p, s) => `<div class="lockbox ${s.level}">`
    + prRow.row(p, {kind: "run", words: `<span class="what">${s.what}</span>`, time: '<span class="age lock">4 min</span>'})
    + cardBar.meta(['<span class="meta">3 actions</span>']) + bar() + "</div>";
  // the byline's age and a grey repo's "as of", as cardOf gives them (the gallery has no secondsSince or when)
  const ageOf = p => `<span class="age" data-age="${esc(p.activeAt)}">${span(Math.max(0, Math.round((Date.now() - Date.parse(p.activeAt)) / 1000)))}</span>`;
  const asOf = s => s.stale ? ' <span class="age">· as of 14:41</span>' : "";
  const cardOf = (p, s) => `<div class="card ${p.turn}${s.stale ? " stale" : ""}" id="pr-payments-123">`
    + (s.level ? lockOf(p, s)
      : prRow.row(p, {kind: prRow.mark(p.turn, s.fix), words: esc(p.reason) + asOf(s), time: ageOf(p)}) + (s.bare ? "" : body(p, s) + bar()))
    + "</div>";
  const VIEWS = {line: prRow.line, opened: prRow.opened};
  const draw = (el, s) => {
    const card = cardOf(s.pr, s);
    el.innerHTML = VIEWS[s.view] ? VIEWS[s.view](s.pr, card) : card;
    if (s.hover) showHover(el, ".onerow");
  };

  part("prrow", {kind: "row", note: "A PR as one row of its band: the mark, the title, the checks, the byline.",
    draw, frame: "band",
    states: {
      normal: {pr: pr("me"), view: "line"},
      hover: {pr: pr("me"), view: "line", hover: true},
      "your turn, open": {pr: pr("me")},
      reviewing: {pr: pr("reviewing", {ci: {state: "green"}}), level: "ok", what: "Reviewing"},
      "reviewing, no update": {pr: pr("reviewing", {ci: {state: "green"}}), level: "slow", what: "Reviewing · no update 6 min"},
      "reviewing, stuck": {pr: pr("reviewing", {ci: {state: "green"}}), level: "stuck", what: "Lock stuck: no update for 11 min"},
      "reviewing, paused": {pr: pr("reviewing", {ci: {state: "green"}}), level: "paused", what: "Paused"},
      "reviewing, closed": {pr: pr("reviewing", {ci: {state: "green"}}), level: "slow", what: "Reviewing · no update 6 min", view: "line"},
      "for the author to fix": {pr: pr("author", {reason: "changes requested"}), fix: true},
      waiting: {pr: pr("author", {reason: "waits for the author", ci: {state: "green"}})},
      opened: {pr: pr("me"), view: "opened"},
      "a grey repo": {pr: pr("me"), view: "line", stale: true},
      "nothing to open": {pr: pr("me"), view: "line", bare: true},
    },
    lacks: {
      disabled: "None. Its button is never disabled: a row always opens or folds its card.",
      busy: "None. A review at work is the blue mark: the reviewing state.",
      error: "None. Failed checks are the red × after the title: the normal state.",
    }});
})();
