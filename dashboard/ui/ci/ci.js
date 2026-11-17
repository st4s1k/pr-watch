// ---------- CI on My PRs: a card's failing checks (others' cards: the page's check pills) ----------
// The card says how the checks stand in the Not ready fold (ui/readyfold/) and, while GitHub blocks the merge, what
// never ran in Merge's line; a required one that runs: ui/cirunning/. Each failing check is a row of that fold, and prw
// draws what it opens to (crates/features/cards/src/minecheck.rs, templates/mine_body.html): "test failed · required ·
// 19:42", the name opening the check's Details on GitHub, Re-run (a GitHub Actions one: its run's failed jobs again,
// on the PR's head), then "re-running · started 01:20" until the check reports; under it its owner (PR Watch's re-run,
// its check session), your session's word on it and the failing-check pass's reading with Copy as prompt. The page
// only reads the failing checks (failing(), first()), makes the prompt text (prompt()) and acts on the two buttons
// (buttons). The card's colour follows: red while a required one fails; only others failing change nothing on top; a
// required one nobody has is your move, its row amber "Your move · 1 failing check" (ui/minemove/'s row()). The
// panel's row says "test failed" when nothing more urgent shows there. The page's act and copyText.
const ciUi = (() => {
  const failing = pr => (pr.ci || {}).failing || [];
  const first = pr => failing(pr).find(c => c.required) || failing(pr)[0];   // the one to name: a required one first
  const keyOf = pr => `${pr.repo}#${pr.number}`;

  const rerunning = c => !!c.rerun && c.rerun.ok && !(c.at && c.at > c.rerun.at);   // a re-run that has not reported
  function prompt(pr, c) {                              // what was found, as text: a required one is the session's to fix
    return `Check ${c.name} of PR #${pr.number} failed${c.required ? " (required: yours to fix, whoever broke it; never only re-run)" : " (not required: does not block the merge)"}.`
      + `\nPR Watch's investigation:\nVerdict: ${c.found.verdict}\n${c.found.details}`;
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
  return {failing, first, prompt, buttons};
})();
