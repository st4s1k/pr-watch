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
is left alone. The maintainer approved queuing both and the watcher hang fix on 2026-10-27 (bin/stuckwatch/).

Then (2026-12-17, topic read-cards): the check loop runs inside the app now, so the app restarts itself. It does so
only when the stopped check does not end within 10 s of its stop. The daily cleanup has the same limit and the same
way out. The old app holds the state folder's lock until its process ends. So the new app checks only after the old
one is gone. Why: a thread cannot be stopped from outside, only its process can, and a second round beside a
stuck one writes the same state twice. The dev chat added this.
