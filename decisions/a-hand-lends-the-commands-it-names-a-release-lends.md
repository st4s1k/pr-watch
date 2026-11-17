---
name: a-hand-lends-the-commands-it-names-a-release-lends
date: 2026-10-19
section: how-we-build
state: in force
---

# A hand lends the commands it names; a release lends its new words (2026-10-19).

A handed change that names `git
rebase --onto A B` or `git cherry-pick S` lets the PR's running sessions run exactly that, with `--continue` and
`--abort`, in the PR's worktree (`bin/handgrants.py`). A word a release adds to the sessions' list reaches running
sessions the same way. The guard's hook says a plain command allowed (`bin/guard/lent.py`), as a launch's permission
list never grows.
Why: Fixing #108 was refused a handed rebase and sat idle an hour; Fixing #108 and #109 were refused `pr-watch-ctl.sh
now`.
