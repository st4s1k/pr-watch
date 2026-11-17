---
name: a-check-that-runs-10-minutes-awake-unpaused-is
date: 2026-10-27
section: product
state: in force
---

# A check that runs 10 minutes awake, unpaused, is saved and restarted by the watcher itself.

It writes where it is
stuck (every thread's stack, the commands it started) to `watcher-stuck-<time>.txt` in the state folder. It also
writes one actions.log line and one notice ("Watcher restarted: no check finished for 10 min; stuck in <place>"). It
ends the commands and the process. The next start of the tick checks again. A slow check that ends inside 10 minutes
is left alone. The maintainer, 2026-10-27: "queue both, and the watcher hang" (bin/stuckwatch/).
