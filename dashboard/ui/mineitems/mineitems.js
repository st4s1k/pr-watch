// ---------- My PRs: the items of an opened card, one shape for every kind ----------
// The maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little
// structure", then "now looks better" to ~/.pr-watch-dev/mockups/specs/mycard-owners-accepted.png (mockups/mycard-rival). What the Not ready fold
// lists (ui/readyfold/, ui/mineopen/), whoever owns it (prw groups them: crates/features/cards/src/mineowners.rs), each in one shape whatever its kind: {kind, id (its owner's
// key in pr.thread.owners), ref (what its caret's label calls it: f1, c14701, check, main), mark (crit, major, minor, comment,
// check, check-soft, conflict), severity, who, name (its GitHub name) and words (a comment's: the row shows "lena: words"), title (part 4: a finding's own, at most 8 words, pr-review writes one, else
// its problem's first sentence; a comment's first line; a check's name and the failing test its pass named, as "build
// failed: TierUsageIT"; the row cuts it to one line with "…"; the opened item holds the full text), fresh (new since the last review), where, call (it
// waits for your call), word (a settled one: what settled it), item (the finding, thread or check itself)}. KINDS lists
// them in the card's order: the review's findings (critical first, ui/findings/) while no review runs, the teammates'
// comments (ui/teamcomments/), the changes the ticket's session handed the fix session (pr.handed, bin/handed/: h1,
// "done" once that session staged it, "pushed" once Auto-push's push carried it; one with a `finding` that is still
// open rides with it: riders() gives it to that finding's details, it has no row of its own), the failing checks (ui/ci/, required
// first), a conflict with the base branch (pr.behindMain, ui/rebase/). open() gives the open ones (prw draws the settled: crates/features/cards/src/minesettled.rs); running() and inConflict() say why one
// is left out. named() gives every item, the findings also while a review runs: what a session was told, in words (ui/itemwords/).
const mineItems = (() => {
  const running = pr => !!pr.background && pr.background.phase === "reviewing";
  const listed = pr => !!pr.review && !running(pr);     // a review's findings show while none runs
  const inConflict = pr => !!pr.behindMain && !!pr.behindMain.conflicts;   // an open item: it leaves the Branch part
  const base = path => String(path || "").slice(String(path || "").lastIndexOf("/") + 1);
  const at = (file, line) => file ? `${base(file)}${line ? ":" + line : ""}` : "";
  const firstLine = text => String(text || "").trim().split("\n")[0].trim();
  const firstSentence = text => (text.match(/^.*?[.!?](?=\s|$)/) || [text])[0];   // no lookbehind: Safari 16.4 and later only
  const titleOf = f => f.title || firstSentence(firstLine(f.problem));   // its own (pr-review writes one), else its first sentence
  const MARK = {critical: "crit", major: "major"};      // a severity's mark; the rest a hollow ring

  const finding = (pr, f) => ({kind: "finding", id: String(f.id), ref: String(f.id), mark: MARK[f.severity] || "minor",
    severity: f.severity || "", title: titleOf(f), fresh: !!pr.review.previousHead && f.since === "new",
    where: f.where || at(f.file, f.line) || "the PR", call: !f.mark && findingsUi.isCall(pr, f), word: f.mark || "", existing: !!f.existing, item: f});
  const NO_LINE = {conversation: "conversation", review: "a review"};   // a comment on no line: where it is
  const comment = t => {
    const words = t.words || firstLine((t.comments[0] || {}).text);   // the row shows "lena: words"; the title keeps the quotes for a screen reader
    return {kind: "comment", id: t.label || t.id, ref: t.label || "comment", mark: "comment", severity: "", who: t.by, name: t.name, words,
      title: `${t.by}: “${words}”`, fresh: false, where: NO_LINE[t.kind] || at(t.path, t.line) || "the PR",
      call: !t.mark && !t.answered && (t.said || {}).state === "your call",
      word: teamUi.wordOf(t), item: t};                 // open as teamUi.open() counts it
  };
  const change = h => ({kind: "change", id: h.id, ref: h.id, mark: "comment", severity: "", title: firstLine(h.what),
    fresh: false, where: "handed", call: false, word: h.closed || (h.done ? (h.done.pushed ? "pushed" : "done") : ""), item: h});
  const check = c => ({kind: "check", id: ownerUi.checkId(c), ref: "check", mark: c.required ? "check" : "check-soft",
    severity: "", soft: !c.required, title: `${c.name} failed${(c.found || {}).failingTest ? `: ${c.found.failingTest}` : ""}`, fresh: false, where: c.required ? "required" : "not required", call: false, word: "", item: c});
  function conflict(pr) {                               // in conflict with its base: one item, yours
    const m = pr.behindMain, files = rebaseUi.conflictFiles(pr), branch = m.branch || "main";
    return {kind: "conflict", id: "conflict", ref: branch, mark: "conflict", severity: "", title: pr.unpushed ? "Conflict solved, not pushed yet" : `Conflicts with ${branch}`,
      fresh: false, where: files.length === 1 ? base(files[0]) : files.length ? `${files.length} files` : "", call: false, word: "", item: m};
  }

  const findings = pr => findingsUi.ordered(pr.review.findings || []).map(f => finding(pr, f));
  const rides = (pr, h) => !h.done && !h.closed && !!h.finding && listed(pr) && findings(pr).some(i => !i.word && i.id === h.finding);
  const riders = (pr, findingId) => (pr.handed || []).filter(h => h.finding === findingId && rides(pr, h));
  const KINDS = [                                       // each kind's items, open and settled, in the card's order
    pr => listed(pr) ? findings(pr) : [],
    pr => teamUi.threads(pr).map(comment),
    (pr, every) => (pr.handed || []).filter(h => every || !rides(pr, h)).map(change),   // every: also the ones inside their finding
    pr => ciUi.failing(pr).map(check),
    pr => inConflict(pr) ? [conflict(pr)] : [],
  ];
  const all = pr => KINDS.flatMap(kind => kind(pr));
  const open = pr => all(pr).filter(i => !i.word);
  const named = pr => [...(pr.review ? findings(pr) : []), ...KINDS.slice(1).flatMap(kind => kind(pr, true))];   // every one, a review running too

  return {open, named, running, inConflict, riders};
})();
