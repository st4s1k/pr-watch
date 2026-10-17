// ---------- Settings › My PRs: its rows of the page's FIELDS table ----------
// FIELDS: New PRs start with Fix on (bin/myprs/autofix.py), Solve conflicts by itself (bin/solveconflict.py), Ask
// again after fixes (bin/reviewask/), Post every reply (bin/teamcomments/readback.py) and how Merge merges
// (bin/automerge/), as
// [key, label, kind, help, section]; checked as you type and by Save with the rules the server sends.
const mineSettings = (() => {
  const FIELDS = [
    ["auto_fix.new_prs", "New PRs start with Fix on", "checkbox", "Each new PR of yours gets its own Auto-fix on the moment PR Watch first sees it, so its findings, comments and failing checks go to its session by themselves. A PR you turn off stays off. Off: a new PR's Auto-fix waits for you, as the PRs open already. Default on.", "mine"],
    ["solve_conflicts.on", "Solve conflicts by itself", "checkbox", "A PR of yours in conflict with main goes to its session to rebase, fix and push, as Solve on its card does, once per main and PR head; with nobody on it, PR Watch's own session takes it. Its review follows the push. Off: a conflict waits for your Solve. Default on.", "mine"],
    ["ask_again.on", "Ask again after fixes", "checkbox", "When a push to a PR of yours loses someone's approval or change request, PR Watch asks them to review again, once per push, after their comments are answered. A push that only rebased loses nothing, unless GitHub dismissed the approval. Off: nobody is asked again. Default on.", "mine"],
    ["post_every_reply.on", "Post every reply", "checkbox", "Your session's reply to a teammate's comment it left as it is goes up by itself: after its push, or at once when no push is due. That comment then holds Merge until its author replies, resolves the thread or approves. Off: such a reply waits for your Post. Default on.", "mine"],
    ["auto_merge.method", "Merge my PRs with", "select", "How Merge, the last switch of My PRs' flow, merges a PR of yours into main once it is approved and green: Squash (the default: one commit), Merge commit or Rebase. The repo must allow it on GitHub; one it refuses says why on the PR's card.", "mine"],
  ];
  return {FIELDS};
})();
