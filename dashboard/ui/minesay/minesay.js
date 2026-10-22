// ---------- My PRs: what a PR of yours waits for, and on whom, in words ----------
// The maintainer (2026-10-08, on #90's card): "invisible spoilers, a lot of information, no structure": the card
// never said what it waits for or on whom. sentence() is the state's words, then its checks ("Checks green."): the
// opened card's sentence while the PR has no checklist yet. opened() is the sentence beside the checklist
// (ui/mineready/): the state's words only, none where the checklist says it. Built
// from what the status already has: the state (the page's mineState), the session told (pr.thread.tell), the
// teammates' open comments (ui/teamcomments/), the checks (pr.ci, ui/ci/; the required ones that run:
// ui/cirunning/) and the approval (pr.reviewDecision). A session goes by its short name, as its items' owner
// lines say it (short()); open() counts the open items: the review's findings and the teammates' comments;
// count() says a number with its noun ("2 findings").
const mineSay = (() => {
  const count = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;
  const verb = (n, one, many) => n === 1 ? one : many;
  const short = (name, repo) => {                       // "API-12-web" in web is "API-12", as bin/owners.py's short()
    const tail = `-${repo}`;
    return name && repo && name.endsWith(tail) && name.length > tail.length ? name.slice(0, -tail.length) : name || "your session";
  };
  const WHO = {                                         // the session told and on the items (bin/devtell.py's state)
    telling: (t, repo) => short(t.name, repo), "no messaging": (t, repo) => short(t.name, repo),
    started: (t, repo) => t.name ? short(t.name, repo) : "the session Auto-fix started",
    starting: () => "the session Auto-fix starts",
  };
  const who = pr => {                                   // nothing told: you; the rest is whose move (ui/minemove/)
    const t = (pr.thread || {}).tell;
    return t && WHO[t.state] ? WHO[t.state](t, pr.repo) : "you";
  };
  const open = pr => (pr.current && pr.review ? findingsUi.left(pr) : 0) + teamUi.open(pr).length;
  const red = pr => (pr.ci || {}).state === "red";      // a required check fails (ui/ci/): it names one

  const watchMoves = pr => (((pr.ready || {}).missing || []).find(m => m.kind === "conflict") || {}).owner === "PR Watch";

  const STATE = {                                       // each state kind's first words (s: mineState(pr))
    findings: pr => open(pr) ? `${count(open(pr), "open finding")} ${verb(open(pr), "waits", "wait")} for ${who(pr)}.`
      : "Waits for you.",                               // fixed locally, or a change request with no open comment
    reviewing: pr => queueRow.held(pr.background) ? "The private review is paused: it goes on next."
      : pr.background.asking ? "The private review runs and may be waiting for your answer." : "The private review runs.",
    queued: (pr, s) => !pr.queued ? "Waits for its private review, which starts by itself."
      : pr.queued.planUntil ? `Its private review waits for your plan's limit, and goes on about ${when(pr.queued.planUntil)}.`
      : pr.queued.usageWait ? `Its private review waits for its ${pr.queued.usageWait.limit}, and goes on about ${when(pr.queued.usageWait.until)}.`
      : pr.queued.pushes && pr.queued.quietUntil ? "Waits until you stop pushing, then its private review starts."
      : `In line for its private review: ${s.when.replace(/^#\d+( · )?/, "")}.`,
    behind: pr => pr.behindMain.conflicts && watchMoves(pr) ? "PR Watch moves it onto main after the PR below merged."
      : pr.behindMain.conflicts ? `In conflict with ${pr.behindMain.branch || "main"}.` : `Behind ${pr.behindMain.branch || "main"}.`,
    basemoved: () => "The PR it builds on moved.",
    unreviewed: pr => pr.review ? (pr.changedSince ? `Changed since its private review: ${pr.changedSince}.` : "Changed since its private review.") : "No private review yet.",
    clean: pr => red(pr) ? "Nothing open from the review." : pr.reviewDecision === "APPROVED" ? "Approved, nothing open."
      : pr.draft ? "Nothing open. It is a draft." : "Nothing open: it waits for a teammate's approval.",
    checks: pr => pr.reviewDecision === "APPROVED" ? "Approved and nothing open." : STATE.clean(pr),   // mockups/ci-running
    waiting: (pr, s) => /[.?!]$/.test(s.say) ? s.say : `${s.say}.`,   // its story waits for someone (ui/waitmark/)
  };
  const CHECKS = {                                      // pr.ci.state (bin/cards/minechecks.py): its words, none for "none"
    green: () => "Checks green.", running: pr => ciRunning.sentence(pr) || "Checks running.",
    red: pr => `The check ${ciUi.first(pr).name} failed.`, amber: pr => `The check ${ciUi.first(pr).name} failed, but it is not required.`,
  };
  function sentence(pr, s) {                            // plain text; "" for nothing to say
    const first = STATE[s.kind] ? STATE[s.kind](pr, s) : "";
    const ci = CHECKS[(pr.ci || {}).state];
    return [first, ci && ci(pr)].filter(Boolean).join(" ");
  }

  function opened(pr, s) {                              // plain text: the sentence beside the checklist; "" for nothing to add
    if (!pr.ready) return sentence(pr, s);
    return ["clean", "checks"].includes(s.kind) || !STATE[s.kind] ? "" : STATE[s.kind](pr, s);
  }

  return {sentence, opened, open, short, count, watchMoves};
})();
