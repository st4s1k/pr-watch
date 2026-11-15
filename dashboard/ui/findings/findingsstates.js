// ---------- the gallery's findings (ui/findings/findings.js): the tour's findings, drawn as a card's open row shows them, only the gallery loads it ----------
// A settled finding and the review's fold are drawn by findingsUi (an open one by prw) from a PR with a review and a thread; here the PR is the tour's (tourPr(), which the page's scripts define before
// this file), so it sits apart from findings.js. crates/features/serve/src/files.rs's LATER lists this file apart, so the page itself never carries it.
(() => {
  const ago = min => new Date(Date.now() - min * 60000).toISOString();   // the gallery's times
  const view = {when: iso => iso.slice(11, 16), seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => "3 min", local: true};
  const f1 = {id: "f1", severity: "critical", file: "src/payments/retry.py", line: 48, problem: "The retry never stops.", fix: "for attempt in range(3):"};
  const f2 = {id: "f2", file: "src/payments/client.py", line: 12, problem: "The timeout is not passed on to the call."};
  const f3 = {id: "f3", severity: "minor", file: "src/payments/names.py", line: 3, problem: "A name is unclear.", mark: "fixed"};
  const said = (who, at, text) => ({who, at, parts: [{kind: "text", text}]});
  const pr = (findings, more = {}, review = {}, thread = {}) => Object.assign(tourPr(), {current: true,
    review: Object.assign({head: "abc1234", findings}, review), thread: Object.assign({threads: {}, owners: {}, waiting: {}, told: {}}, thread)}, more);
  const draw = (el, {pr, id, shows}) => {
    const f = pr.review.findings.find(x => x.id === id);
    el.innerHTML = shows === "review" ? findingsUi.review(pr) : shows === "settled" ? findingsUi.settled(pr, f, view) : "";
    findingsUi.bind(el); threadUi.bind(el); queueMicrotask(() => foldUi.bind(el));
  };
  part("findings", {kind: "other", frame: "panel", note: "A settled finding opened on a My PRs card, and the review's fold (an open one is prw's: templates/mine_body.html).", draw, states: {
    "settled, fixed": {pr: pr([f3], {}, {}, {threads: {f3: [said("API-12", ago(30), "renamed it")]}}), id: "f3", shows: "settled"},
    "settled, not relevant": {pr: pr([Object.assign({}, f2, {mark: "not relevant", why: "The call has its own timeout."})]), id: "f2", shows: "settled"},
    "the review's fold": {pr: pr([f1, f2, f3], {}, {summary: "Two findings are open.", previousHead: "9f8e7d6", acs: [{ac: "1", says: "Retries three times.", verdict: "met", file: "src/payments/retry.py", line: 48, test: "retriesThreeTimes"},
      {ac: "2", says: "Never pays twice.", verdict: "met", file: "src/payments/client.py", line: 12}], fixed: [
      {file: "src/payments/retry.py", line: 40, link: "#", problem: "The retry had no limit."},
      {file: "src/payments/client.py", line: 9, link: "#", problem: "The client was not closed."},
      {where: "description", problem: "The title named the old call."}]}), id: "f1", shows: "review"},
  }, lacks: {
    disabled: "None. Its controls are never disabled: Send is gone while told, not greyed.",
    busy: "None. A settled finding is text.",
    error: "None. A finding is text; a failed send shows on the card's own line.",
  }});
})();
