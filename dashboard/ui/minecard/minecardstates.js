// ---------- the gallery's minecard (ui/minecard/minecard.js): the tour's PR as a card, only the gallery loads it ----------
// mineCard.html() draws the card from a PR as prw says it (mineState, mineSteps, mineFold) and a view; here the PR is the tour's (tourPr(),
// which the page's scripts define before this file), so it sits apart from minecard.js. crates/features/serve/src/files.rs's LATER lists
// this file apart, so the page itself never carries it.
(() => {
  const view = {when: () => "14:12", seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => "3 min", local: true, age: () => '<span class="age">2 h</span>',
    button: () => '<button class="linkbtn revnow">Review now</button>', said: {}, next: (pr, what) => `The next private review starts after ${what}.`};
  const ago = min => new Date(Date.now() - min * 60000).toISOString();
  const f1 = {id: "f1", severity: "critical", file: "src/payments/retry.py", line: 48, problem: "The retry never stops.", fix: "for attempt in range(3):"};
  const f2 = {id: "f2", file: "src/payments/client.py", line: 12, problem: "The timeout is not passed on to the call."};
  const f3 = {id: "f3", severity: "minor", file: "src/payments/names.py", line: 3, problem: "A name is unclear.", mark: "fixed"};
  const mark = f => Object.assign({}, f, {mark: "fixed"});
  const pr = more => Object.assign(tourPr(), {current: true, autoFix: {on: false}}, more);
  const state = (kind, word, colour, rank, needs, when) => ({kind, word, colour, rank, needs, when});   // as prw says it (pr.mineState)
  const review = findings => ({head: "abc1234", reviewedAt: ago(3600), fixed: [], findings});
  const step = (name, st, fact, more) => Object.assign({name, state: st, fact, lead: fact, clock: "", since: "", link: null, hint: "", push: 0, person: false,
    life: "", doing: "", doingClock: "", doingSince: ""}, more);
  const steps = [step("Review", "done", "14:12 · 3 found"), step("Fix", "wait", "2 findings"), step("Push", "wait", "after the fixes"), step("Merge", "wait", "2 findings")];
  const owner = {kind: "plain", name: "PAY-12", said: "PAY-12"};
  const row = (id, severity, title) => ({id, point: 1, kind: "finding", ref: id, mark: severity === "critical" ? "crit" : "minor", severity, glyph: "", title, who: "", words: "",
    link: null, fresh: false, existing: false, call: false, clock: null, tip: "", body: false, open: false, part: `row ${id}`, owner});
  const fold = {line: {state: "not", left: 2, checks: false}, told: false, heads: [], open: true, rows: [row("f1", "critical", "The retry never stops"),
    row("f2", "minor", "The timeout is not passed on")], soft: null, green: ""};
  const closed = more => pr(Object.assign({mineState: state("clean", "Nothing open", "green", 5, false, "#123 · 14:12"), review: review([mark(f1), mark(f2), f3]),
    ready: {ready: false, approval: false, missing: [], line: {state: "review", checks: false, items: []}}}, more));   // as ready.py says it
  const draw = (el, {pr}) => {
    el.innerHTML = `<div class="band mine">${mineCard.html(pr, undefined, undefined, undefined, view)}</div>`;
    const fix = el.querySelector(".fixslot");
    if (fix) autofixUi.draw(fix, {on: false, pr: "payments#123", onFlip: () => {}});
    mineGroups.bind(el); findingsUi.bind(el);
  };
  part("minecard", {kind: "card", frame: "panel", draw, note: "A PR of yours as one card: its row, and opened, its steps, fold, Review row and bar. A running review is the prrow part's.", states: {
    "closed": {pr: closed()},
    "not reviewed yet": {pr: pr({mineState: state("unreviewed", "Not reviewed yet", "grey", 4, false, "#123"), review: null})},
    "open, two findings": {pr: pr({mineState: state("findings", "2 findings · 1 critical", "amber", 0, true, "#123 · 14:12"), review: review([f1, f2, f3]),
      mineSteps: steps, mineFold: fold})},
    "a grey repo": {pr: closed({stale: true})},
  }});
})();
