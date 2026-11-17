---
name: a-check-gives-up-on-a-host-at-its-first-network
date: 2026-09-30
section: product
state: in force
---

# A check gives up on a host at its first network failure; the chip says "Stopped" only when the watcher is not loaded or no check started 5 min after one was due.

The first call of a check to each host waits 10 s at most. After a call
that cannot reach it, the check's other calls to it fail at once with that error. The next check tries again. A check
that runs long says "Checking… slow". Why: the maintainer: "what is happening to the watcher, why is it stopped?".
With the VPN off every call waited ~2 min, one check took 20+ min, and the chip said Stopped while the watcher ran.
