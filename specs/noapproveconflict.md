# No approval on a branch that must be updated first

The maintainer (2026-10-02), on billing (head 97e79af): the pass approved the PR while its triage note said "Update
the branch: main moved to 302518f (PR 65), and GradeMarketIntegrationTestHelper.java L134 now conflicts with main's
L134 ... Stale main is red for the same reason", and GitHub showed "This branch has conflicts that must be resolved":
"the bot approved changes even with conflicts which is stupid, cause after rebase the approval will be dismissed".

Build:
- end-pass refuses an approval when the PR conflicts with its base (GitHub's mergeable state CONFLICTING, or the
  pass's own trial merge found a conflict) or its required "Stale main" check is red: the branch must be updated, and
  the push that does it dismisses the approval. The verdict is then the triage note only, saying it plainly: "Nothing
  outstanding in the code. Approval after the branch is updated (conflicts with main in <files> / Stale main red)."
  Never a change request for it (decision: no rebase request); the lock comes off as always.
- The card: under Author must fix (the red Stale main pill / "Conflicts with main"), not Ready / approved.
- The next pass after the author's push: when `git range-diff` shows the PR's own patches unchanged (only the base
  moved), the pass checks only that and the conflict's resolution, not the whole PR again; then it approves as usual
  (Approve by itself, rules per repo/author as today).
- The skill (skills/pr-review) and end-pass say the same rule; DECISIONS.md: in "The review never waits for CI" add
  that an approval is held while the branch conflicts or Stale main is red (not waiting for CI: the review is posted,
  only the approval waits for the update), with the maintainer's words.
- Tests (fake gh): end-pass with mergeable CONFLICTING refuses --approve and posts the note; with Stale main red the
  same; with neither it approves as before; after a rebase push with equal range-diff the next pass is the short one.
