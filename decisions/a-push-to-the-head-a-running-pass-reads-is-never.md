---
name: a-push-to-the-head-a-running-pass-reads-is-never
date: 2026-10-02
section: product
state: in force
---

# A push to the head a running pass reads is never shown in the queue; it stays and runs only if that pass ends by itself with nothing recorded.

The log, actions.log, says "the running review already reads it". A pass that records drops
it at its start. A Stop, a second time-limit stop or a pass that died takes it off too (not tried again). A newer
head shows "again after the pass that runs now".
Why: the maintainer asked why duplicate jobs appeared in the queue. Dropping the entry outright would lose the review of
that push when the running pass records nothing (the watcher reports each head once).
