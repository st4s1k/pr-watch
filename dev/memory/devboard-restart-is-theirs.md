---
name: devboard-restart-is-theirs
description: "never start, restart or reopen the devboard after a tools ship; the maintainer presses the window's Restart to update"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 83f8836f-0561-4a65-a28e-41a3e32cd227
  modified: 2026-10-31T02:29:00.136Z
---

Never start, restart or reopen the devboard (the egui window) when tools ship or a board item lands: not by hand, not by a background waiter. The maintainer restarts it with the window's own "Restart to update" button.

**Why:** a dev-chat waiter of 2026-10-30 18:14 ("until no board items are queued; sleep 300; run-queue.sh board-window restart") opened a second window beside theirs, since `restart` with no place ignores the pid file. The maintainer, 2026-10-31: "do not start new devboards anymore when tools ship, I'll do it myself with the restart button".

**How to apply:** after a tools ship, at most one line that the devboard has a newer version; never run `run-queue.sh board-window` or `board-window restart`. See [[devboard-name]], [[dev-board-instrument-look]].
