---
name: a-review-pass-does-pr-watchs-bookkeeping-in-two
date: 2026-10-30
section: product
state: in force
---

# A review pass does pr-watch's bookkeeping in two commands: `review start-pass` and `review end-pass`.

The start
claims, locks and starts the status loop. The end takes the lock off (kept shown), posts the verdict and the triage
note, marks and releases, the release also when a step fails. The single steps stay for a pass by hand.
Why: the maintainer wondered why bookkeeping took so many model turns, since about 20 of one pass's 47 actions were pr-watch's own steps.
Then (2026-11-03): the lock is a pass's only change request. When findings stand (`--verdict request`), the end posts
no review, as the old app did. The Rust port of 2026-10-30 posted a new change request there, and a teammate's PR
stayed blocked by it.

Then (2026-12-22): `watch-prs.py` is gone. Both commands are words of `review` now (`crates/action/src/action/pass.rs`).
Was: A review pass does pr-watch's bookkeeping in two commands: `watch-prs.py start-pass` and `end-pass`.
