---
name: a-review-pass-does-pr-watchs-bookkeeping-in-two
date: 2026-10-30
section: product
state: in force
---

# A review pass does pr-watch's bookkeeping in two commands: `watch-prs.py start-pass` and `end-pass`.

The start
claims, locks and starts the status loop. The end takes the lock off (kept shown), posts the verdict and the triage
note, marks and releases, the release also when a step fails. The single steps stay for a pass by hand.
Why: the maintainer: "bookkeeping takes a lot of actions, I wonder why"; each action is a model turn, and about 20 of
one pass's 47 were pr-watch's own steps.
Then (2026-11-03): the lock is a pass's only change request. When findings stand (`--verdict request`), the end posts
no review, as the old app did. The Rust port of 2026-10-30 posted a new change request there, and a teammate's PR
stayed blocked by it.
