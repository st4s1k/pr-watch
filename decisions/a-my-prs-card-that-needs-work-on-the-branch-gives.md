---
name: a-my-prs-card-that-needs-work-on-the-branch-gives
date: 2026-10-01
section: product
state: in force
---

# A My PRs card that needs work on the branch gives a line and a prompt; it changes nothing on GitHub unless you press Rebase now, or Auto-rebase is on: then My PRs rebases and pushes a PR of yours that fell behind main.

A branch
behind main (its Stale main check red, or main's head not in it) or in conflict with main says so in red. It comes
with Copy as prompt. That text states the branch's state only (main's sha, the branch's base, the files in conflict),
no rebase or push step. Why: the maintainer chose "only prompts ... or at least a message visible in UI red" over an
Update branch button; then "need a job that will monitor main changes, fetch periodically, and if main moved, rebase
open PRs", "I think it should be a part of that app instead", "try to ship auto rebase my prs until I arrive, I want
them rebased"; the prompt's text, "copy as prompt shouldn't instruct to do anything dangerous".
Then (2026-11-24): Auto-rebase also rebases a PR of yours that sits in Your call and is behind main. The check moves
it to Behind main once two checks show the fact, and the rebase runs as for any PR behind main. The rule sits where
the hold sits, in `Pr::holds` for Your call, with one flag in the picture. It needs the global Auto-rebase switch,
the card's own switch and the working hours. A Your call the rebase made itself, from Behind main or Conflicts with
main, stays, so the rebase never loops. Staged fixes and conflicts outrank Behind main and keep their hold. Why: the
maintainer, 2026-11-24, "I don't see an issue with rebasing while something waits for me" on [rebase-1]. Until then
only Rebase now lifted such a PR. The item is "Auto-rebase rebases a PR of yours that is behind main while it waits
in Your call".
