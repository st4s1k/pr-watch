---
name: after-an-update-the-long-running-processes-run-the
date: 2026-10-07
section: product
state: in force
---

# After an update the long-running processes run the new code, never a mix.

A process keeps the modules it loaded,
and its next lazy import reads the new files. The update signals this install's dashboard server once its swap is done
(`bin/updaterestart.py`, SIGUSR1). It signals only a server of this install that still runs, on older code, never the
process that updates. The server restarts on it once the update has ended. A restart begun while one runs waits for
its end, and one stopped meanwhile starts none (`dashboard/newcode.py`, Restart). So it never starts on files still
being replaced nor cuts off a re-apply that runs in it. A server on older code also restarts at its next request (any
request) and at its own loop's turn (15 s). The review timer starts again on new code, in its place (exec), before its
next turn (`codeswap.turns`). The watcher's start whose update swapped the code skips its skill step
(`bin/skilltalk.py`). The next start runs it on the new code. A skill clash is marked asked before its message goes,
so a failure after the send never sends it twice.
Why: 2026-10-07, after the update to v1.91.4 a process on the old code failed two minutes later on a module the
release had renamed: "background failed: No module named 'talkcarry'". Then the new skill step met the old messenger
in the start that installed it, and failed after its message went (`messenger.MISSED`).
