---
name: devboard-restart-is-theirs
description: "after every tools item pushed: kill the old devboard first, then board-window restart at its place; never two windows"
metadata:
  node_type: memory
  type: feedback
  originSessionId: b1001663-9beb-4550-b13b-5f032b487ac3
  modified: 2026-10-31T02:49:20.337Z
---

After every tools item pushed to main, restart the devboard (the egui window): main fast-forwarded, the window built, the OLD window killed first, then `run-queue.sh board-window restart <x,y,w,h>` (the old window's place, from its args) opens the new one. The window's Restart button has no outside API; plain `board-window` ignores a place.

**Why:** 2026-10-30 a waiter ran `board-window restart` without killing the old one and opened a second window; the maintainer took restarts over (2026-10-31 02:29). At 04:50 the same night they handed it back: "restart the devboard after every item built in queue", "make sure to kill the old bord before starting a new one", "let me allow you to kill", "or execute restart if you can, if there's an api".

**How to apply:** a session-local loop does it (scratchpad board-follow.sh: tail queue.log for "[tools] pushed"). Re-arm it after /clear or a restart. See [[devboard-name]], [[dev-board-instrument-look]].

A tools push whose message says "Live after dev/setup.sh <part>" gets that part run right after it, by me.
**Why:** 2026-11-02 /settle shipped at 12:01 and was live only at 12:55, when I ran `dev/setup.sh hooks` and linked its
skill into .claude/skills.
