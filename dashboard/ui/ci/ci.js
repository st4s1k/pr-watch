// ---------- CI on My PRs: a card's failing checks (bin/minechecks.py; others' cards: the page's check pills) ----------
// The card's Checks part says it in one line (summary()): "✕ 1 failed · 9 of 10 passed", red when GitHub requires
// it, amber when not; every one green: "✓ all 9 passed", green; a required one that runs: ui/cirunning/. While GitHub
// blocks the merge, it counts only what ran and names what never ran: "✓ 3 passed · test, Code Quality never ran". Each
// failing check is a row of the Open part (ui/mineopen/), opened to one(): "test failed · required · 19:42", the
// name opening the check's Details on GitHub; a GitHub Actions one ends with Re-run (dashboard/checkrerun.py: its run's
// failed jobs again, on the PR's head), then "re-running · started 01:20" until the check reports.
// The card's colour follows: red while a required one fails (the review's word stays), amber for only others over a
// calm green or grey; a required one nobody has is your move, its row amber "Your move · 1 failing check"
// (ui/minemove/'s row()). The panel's row says "test failed" when nothing more urgent shows there. Under a check a failing-check
// pass read (bin/checkpass.py): its verdict as a fold's line, what failed, why and the fix inside (a red check of
// yours is yours to fix, whoever broke it: no "the choice is yours"), and Copy as prompt; nothing of it goes to
// GitHub. Under its line its owner (ui/owner/): PR Watch's re-run when judged flaky,
// else the session it went to; then your session's word on it (`reply … check:<name>`), as a finding's thread
// (ui/thread/). The page's esc, state and copyText; when and the prompt's icon are props.
const ciUi = (() => {
  const failing = pr => (pr.ci || {}).failing || [];
  const first = pr => failing(pr).find(c => c.required) || failing(pr)[0];   // the one to name: a required one first
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const opened = new Set();                             // the folds you opened: a redraw keeps them open

  const name = c => c.url                               // the check's name, its Details on GitHub when it has some
    ? `<a class="nm" href="${esc(c.url)}" target="_blank" rel="noopener" title="${esc(c.name)}: its Details on GitHub">${esc(c.name)}</a>`
    : `<span class="nm">${esc(c.name)}</span>`;
  const rerunning = c => !!c.rerun && c.rerun.ok && !(c.at && c.at > c.rerun.at);   // a re-run that has not reported
  function rerun(pr, c, when) {                         // the line's end: Re-run, or your re-run running
    if (rerunning(c) && c.rerun.by === "you") return ` · <span class="cirerun">re-running · started ${esc(when(c.rerun.at))}</span>`;
    return c.run && !rerunning(c) ? ` <button class="linkbtn" data-cirerun="${esc(keyOf(pr))}" data-check="${esc(c.name)}"
      title="Run this check's failed jobs again on GitHub">Re-run</button>` : "";
  }
  function one(pr, c, when, icon = "") {                // a failing check: its line, its owner, your session's word, the pass's reading
    return `<div class="cifail ${c.required ? "red" : "amber"}">${name(c)} failed${c.required ? " · required" : ""}${
      c.at ? ` · ${esc(when(c.at))}` : ""}${rerun(pr, c, when)}</div>${ownerUi.check(pr, c)}${word(pr, c, when)}${found(pr, c, when, icon)}`;
  }
  const lines = (pr, when, icon = "") => failing(pr).map(c => one(pr, c, when, icon)).join("");   // required first (bin/cardread.py's order)
  function word(pr, c, when) {                          // your session's word on it, as a finding's thread
    return threadUi.thread(pr.thread, ownerUi.checkId(c), when, keyOf(pr));
  }
  const never = pr => (pr.missingChecks || []).length   // while GitHub blocks it: the checks it never ran (bin/myprs/missingchecks.py)
    ? `<span class="cirest"> · ${esc(pr.missingChecks.join(", "))} never ran</span>` : "";
  function summary(pr) {                                // the Checks part's line: "✓ all 10 passed", "✕ 1 failed · 9 of 10 passed",
    const ci = pr.ci || {}, n = ci.passed || 0, bad = failing(pr).length, all = n + bad + (ci.running || 0);   // those that run count too
    if (bad) return `<div class="cisum"><span class="cibad ${ci.state === "red" ? "red" : "amber"}">✕ ${bad} failed</span>${
      n ? `<span class="cirest"> · ${n} of ${all} passed</span>` : ""}${never(pr)}</div>`;   // "… · test never ran"; else ""
    if (ci.state !== "green" || !n) return "";
    return never(pr) ? `<div class="cisum"><span class="cipass">✓ ${n} passed</span>${never(pr)}</div>`   // no "all": some never ran
      : `<div class="cipass">✓ ${n === 1 ? "1 passed" : `all ${n} passed`}</div>`;
  }
  function found(pr, c, when, icon) {                   // the pass's reading of this check, under its line
    const f = c.found;
    if (!f) return "";
    const fold = `${keyOf(pr)} ${c.name}`;
    return `<div class="cifound ${c.required ? "red" : "amber"}"><details data-cifold="${esc(fold)}"${opened.has(fold) ? " open" : ""}><summary>${esc(f.verdict)}</summary><pre>${esc(f.details)}</pre></details>`
      + `<div class="fhead">Investigated${f.at ? ` · ${esc(when(f.at))}` : ""} <button class="linkbtn" data-cicopy="${esc(keyOf(pr))}" data-check="${esc(c.name)}" title="The check's investigation as text, to paste into a session open in this repo">Copy as prompt${icon}</button></div></div>`;
  }
  function prompt(pr, c) {                              // what was found, as text: a required one is the session's to fix
    return `Check ${c.name} of PR #${pr.number} failed${c.required ? " (required: yours to fix, whoever broke it; never only re-run)" : " (not required: does not block the merge)"}.`
      + `\nPR Watch's investigation:\nVerdict: ${c.found.verdict}\n${c.found.details}`;
  }
  function bind(root) {                                // each fold remembers that you opened it
    root.querySelectorAll("details[data-cifold]").forEach(d => d.ontoggle = () => d.open ? opened.add(d.dataset.cifold) : opened.delete(d.dataset.cifold));
  }
  const pressed = (key, check) => {                    // the PR and its failing check a button names
    const pr = (state.myPrs || []).find(p => keyOf(p) === key);
    return [pr, pr && failing(pr).find(one => one.name === check)];
  };
  const buttons = {                                     // bindButtons' data-<name>: what each does
    cicopy: b => {
      const [pr, c] = pressed(b.dataset.cicopy, b.dataset.check);
      if (c && c.found) copyText(prompt(pr, c), "the prompt");
    },
    cirerun: b => {
      const [pr, c] = pressed(b.dataset.cirerun, b.dataset.check);
      if (c && !rerunning(c)) act("check-rerun", b, {repo: pr.repo, pr: pr.number, check: c.name});
    },
  };
  function over(pr, s) {                                // s: the card's state by its review; with its checks' colour
    const red = failing(pr).find(c => c.required);
    if (red) return Object.assign({}, s, {colour: "red", needs: true, rank: Math.min(s.rank, 1),
      panel: s.needs || s.kind === "reviewing" ? "" : `${red.name} failed`});
    return failing(pr).length && (s.colour === "green" || s.colour === "grey") ? Object.assign({}, s, {colour: "amber"}) : s;
  }

  function draw(el, {pr, when}) {                       // a word's folds measured once the gallery shows it
    el.innerHTML = `<div class="card">${lines(pr, when)}</div>`; queueMicrotask(() => foldUi.bind(el));
  }
  const check = (name, required, more = {}) => Object.assign({name, required, url: `https://github.com/acme/api/actions/runs/1/job/${name.length}`,
    run: "1", at: "2026-10-06T19:42:00Z"}, more);
  const of = (...checks) => ({pr: {repo: "api", number: 199, ci: {state: checks.some(c => c.required) ? "red" : "amber", failing: checks}}, when: () => "19:42"});
  const reading = {verdict: "infra, not this PR: the Kafka test container crashed as it launched; a re-run should clear it.",
    details: "- What failed: CreateBrandIntegrationTest never ran: Container startup failed for image apache/kafka-native.\n"
      + "- Why it is not the PR: the PR changes only the chart; main hit the same crash in run 370194.\n"
      + "- Suggestion: nothing to change here. Re-run the failed job.", at: "2026-10-06T19:50:00Z"};
  const said = (shown, name, text) => {                 // your session's word on the check
    const one = {who: "API-12", at: "2026-10-06T19:48:00Z", parts: [{kind: "text", text}]};
    shown.pr.thread = {threads: {[ownerUi.checkId({name})]: [one]}};
    return shown;
  };
  return Object.assign(part("ci", {draw, frame: "panel ci-frame", states: {
    "a required check": of(check("test", true)),
    "only one not required": of(check("PR Size Labeler", false)),
    "both, a long name, no link": of(check("integration-tests-against-the-staging-database-with-seed-data", true, {url: null, run: null}),
      check("labeler", false, {at: null})),
    "a required check a pass read": of(check("test", true, {found: reading})),
    "your re-run of it, running": of(check("test", true, {rerun: {at: "2026-10-06T19:50:00Z", ok: true, why: "", by: "you"}})),
    "your session's word on one": said(of(check("labeler", false)), "labeler",
      "noted, no change: not required, it only labels the size"),
  }}), {failing, one, summary, name, over, first, prompt, bind, buttons});
})();
