// ---------- A review's five stages: Next check, Queue, Get code, Review, Result ----------
// The maintainer: "when I toggle Auto-review, no idea what's going on, what is being prepared, what are the stages of
// autoreview, at what stage am I now?". Each stage done, current or waiting, with a few words; the running Review cut
// in one part per step of the review (ui/cardsteps/). Since look A no row draws them: Reviewing now's bar
// (ui/reviewrail/, in four sections) and a My PRs row whose review runs (ui/minerow/) do. stages() builds them from what the status
// already has (the queue entry and its preparing mark, bin/preparing.py, the review's record and lock); result() is
// the last review's here, on a PR row's review line (ui/sessionline/): amber findings, green nothing found, red a pass
// that stopped before its end; found(n) the same for n findings; nextIn() is the seconds to the next check, the
// header's chip's. props.page: the page's when and span.
const stageLine = (() => {
  const NAMES = ["Next check", "Queue", "Get code", "Review", "Result"];
  const GETTING = {clone: () => "cloning the repo", fetch: head => `fetching ${head}`, start: () => "starting the reviewer"};
  const short = head => String(head || "").slice(0, 7);
  const findings = n => `${n} finding${n === 1 ? "" : "s"}`;
  const found = n => n ? {tone: "amber", words: findings(n)} : {tone: "green", words: "Nothing found"};   // a review's findings
  const between = (page, from, to) => from && to ? page.span(Math.max(0, Math.round((Date.parse(to) - Date.parse(from)) / 1000))) : "";
  const waited = (page, from, to) => between(page, from, to) ? `waited ${between(page, from, to)}` : "taken";   // an older record
  const review = b => b && !b.checks && !b.conflict ? b : null;   // a short pass (a failing check's, a conflict's) is none
  // the seconds to the next check, from the last one's end as the watcher counts (the header's chip); 0: due
  const nextIn = w => w.lastEnd ? Math.round((Date.parse(w.lastEnd) + (w.interval || 60) * 1000 - Date.now()) / 1000) : 0;

  function result(pr) {                                // {tone, words} of the last review here, or null: none
    const b = review(pr.background), open = b && b.phase !== "reviewing" ? b : null;
    if (open && !open.reviewed) return {tone: "red", words: "stopped early"};   // its window open, no finished steps
    if (!(open || pr.past)) return null;                // a review of this Mac's
    return pr.readyAt || pr.myOpenThreads ? found(pr.readyAt ? 0 : pr.myOpenThreads)
      : {tone: "green", words: pr.reviewDecision === "APPROVED" ? "Approved" : "Reviewed"};
  }

  function stages(pr, props) {                          // props: {queueWords, page}; null: no line
    const b = review(pr.background), q = pr.queued, run = !!b && b.phase === "reviewing" || !!pr.liveLock;   // a lock
    const pass = run && b || {};                         // read from GitHub: no record here
    const lock = pr.lock && pr.lock.step ? pr.lock : run && b && b.progress || {};
    const got = !run && q && q.preparing;
    const at = run ? (lock.step ? 3 : 2) : got ? 2 : q ? 1 : -1;   // the current one
    if (at < 0) return null;
    const head = short(pr.head);
    const queuedAt = q ? q.at : pass.queuedAt, page = props.page;
    const done = [queuedAt ? `seen ${page.when(queuedAt)}` : "seen", got ? waited(page, q.at, got.at) : waited(page, pass.queuedAt, pass.startedAt),
      head || "done"];                                  // Review: running, never done here
    const now = ["", props.queueWords || "queued", got ? GETTING[got.what](head) : "starting the reviewer",   // Next check: always done
      (lock.detail || "").split(" · ").pop() || lock.name || ""];
    return NAMES.map((name, i) => i < at ? {name, state: "done", words: done[i]}
      : i === at ? {name, state: "now", words: now[i], parts: i === 3 ? cardSteps.parts(lock) : []}   // ui/cardsteps/
      : {name, state: "wait", words: ""});
  }

  // what the done stages say ("seen 11:15", "waited 0 s", the head): the running card's meta line; the bare fallbacks
  // ("seen", "taken", "done": an older record, no head) mean nothing without their stage's name, so they stay out
  const BARE = ["seen", "taken", "done"];
  const facts = list => (list || []).filter(s => s.state === "done" && !BARE.includes(s.words)).map(s => s.words);

  return {stages, facts, result, found, nextIn};
})();
