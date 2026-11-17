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
