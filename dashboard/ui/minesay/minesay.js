// ---------- My PRs: what a PR of yours waits for, and on whom, in words ----------
// The maintainer (2026-10-08, on #90's card): "invisible spoilers, a lot of information, no structure": the card
// never said what it waits for or on whom. waits() is the closed row's line under its state words ("waits for
// API-12"), "" where the state's own fact stays; sentence() is the opened row's first line, one muted sentence under
// the row (mockups/card-structure: .mk-sub): what it waits for and on whom, then its checks ("Checks green."). Built
// from what the status already has: the state (the page's mineState), the session told (pr.thread.tell), what waits
// for your call (ui/needsyou/), the teammates' open comments (ui/teamcomments/), the checks (pr.ci, ui/ci/; the
// required ones that run: ui/cirunning/) and the approval (pr.reviewDecision). A session goes by its short name, as
// its items' owner lines say it. The page's esc; when is a prop.
const mineSay = (() => {
  const count = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;
  const verb = (n, one, many) => n === 1 ? one : many;
  const short = (name, repo) => {                       // "API-12-web" in web is "API-12", as bin/owners.py's short()
    const tail = `-${repo}`;
    return name && repo && name.endsWith(tail) && name.length > tail.length ? name.slice(0, -tail.length) : name || "your session";
  };
  const UNTOLD = {"not reached": "you to pick another session"};   // its last message did not reach it: Tell again
  const WHO = {                                         // the session told (bin/devtell.py's state): who the items wait for
    telling: (t, repo) => tellingUi.untold(t) ? UNTOLD[t.told.status] || "you"
      : t.told && t.told.status === "held" ? `your approval in ${short(t.name, repo)}` : short(t.name, repo),
    "no messaging": (t, repo) => short(t.name, repo),
    started: (t, repo) => t.name ? short(t.name, repo) : "the session Auto-fix started",
    starting: () => "the session Auto-fix starts",
    none: () => "a session to claim it", ended: () => "you to pick the next session",
    "not mine": () => "you to pick another session",
  };
  const who = pr => {                                   // Auto-fix off, telling stopped, a start that failed: you
    const t = (pr.thread || {}).tell;
    return t && WHO[t.state] ? WHO[t.state](t, pr.repo) : "you";
  };
  const open = pr => (pr.current && pr.review ? findingsUi.left(pr) : 0) + teamUi.open(pr).length;
  const red = pr => (pr.ci || {}).state === "red";      // a required check fails (ui/ci/): it names one

  const STATE = {                                       // each state kind's first words (s: mineState(pr))
    findings: pr => open(pr) ? `${count(open(pr), "open finding")} ${verb(open(pr), "waits", "wait")} for ${who(pr)}.`
      : "Waits for you.",                               // fixed locally, or a change request with no open comment
    reviewing: pr => queueRow.held(pr.background) ? "The private review is paused: it goes on next."
      : pr.background.asking ? "The private review runs and may be waiting for your answer." : "The private review runs.",
    queued: (pr, s) => !pr.queued ? "Waits for its private review, which starts by itself."
      : pr.queued.pushes && pr.queued.quietUntil ? "Waits until you stop pushing, then its private review starts."
      : `In line for its private review: ${s.when.replace(/^#\d+( · )?/, "")}.`,
    behind: pr => pr.behindMain.conflicts ? `In conflict with ${pr.behindMain.branch || "main"}.` : `Behind ${pr.behindMain.branch || "main"}.`,
    basemoved: () => "The PR it builds on moved.",
    unreviewed: pr => pr.review ? "Changed since its private review." : "No private review yet.",
    clean: pr => red(pr) ? "Nothing open from the review." : pr.reviewDecision === "APPROVED" ? "Approved, nothing open."
      : pr.draft ? "Nothing open. It is a draft." : "Nothing open: it waits for a teammate's approval.",
    checks: pr => pr.reviewDecision === "APPROVED" ? "Approved and nothing open." : STATE.clean(pr),   // mockups/ci-running
    waiting: (pr, s) => /[.?!]$/.test(s.say) ? s.say : `${s.say}.`,   // its story waits for someone (ui/waitmark/)
  };
  const CHECKS = {                                      // pr.ci.state (bin/minechecks.py): its words, none for "none"
    green: () => "Checks green.", running: pr => ciRunning.sentence(pr) || "Checks running.",
    red: pr => `The check ${ciUi.first(pr).name} failed.`, amber: pr => `The check ${ciUi.first(pr).name} failed, but it is not required.`,
  };
  const WAITS = {                                       // the closed row's line by state kind; the others keep their fact
    findings: pr => `waits for ${open(pr) ? who(pr) : "you"}`,
    checks: (pr, when) => ciRunning.waits(pr, when),   // "running since 17:24 · then Merge merges it"
    clean: pr => red(pr) ? `${ciUi.first(pr).name} failed` : pr.reviewDecision === "APPROVED" ? "approved"
      : pr.draft ? "" : "waits for an approval",
  };

  function sentence(pr, s) {                            // plain text; "" for nothing to say
    const calls = needsYouUi.count(pr);
    const first = calls ? `${count(calls, "item")} ${verb(calls, "needs", "need")} your call.` : STATE[s.kind] ? STATE[s.kind](pr, s) : "";
    const ci = CHECKS[(pr.ci || {}).state];
    return [first, ci && ci(pr)].filter(Boolean).join(" ");
  }

  function waits(pr, s, when) {                         // plain text: what the closed row waits for, or ""
    if (!WAITS[s.kind]) return "";
    return needsYouUi.count(pr) ? "waits for you" : WAITS[s.kind](pr, when);
  }

  const html = (pr, s) => (text => text ? `<div class="msay">${esc(text)}</div>` : "")(sentence(pr, s));
  return {sentence, waits, html};
})();
