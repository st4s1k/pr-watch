---
name: devboard-name
description: "The dev board's window is called \"the devboard\", never \"the board window\"; it is the only one"
metadata:
  node_type: memory
  type: feedback
  originSessionId: dbcfb3fc-d0f8-43be-a8e1-7dec8c6d9860
  modified: 2026-10-30T12:09:24.193Z
---

Call the egui window (code in dev/board-window/) "the devboard", in replies, item titles and texts. Never "the board
window" or "the window".

**Why:** the maintainer, 2026-10-30: "don't call it board window, it's devboard, the actual one, no other one exists"
(the old plugin board is gone).

**How to apply:** in every reply and in briefs for agents that write item titles, DECISIONS or screen text. The crate
and program are `prw-dev`, and the folder name `board-window` stays as a code path. See [[dev-board-instrument-look]].

The program was renamed `prw-dev`, folded into devboard-install (the maintainer, 2026-11-04: "I don't like board window name", then "prw-dev, go ahead"). Name it `prw-dev` in new items; the window stays "the devboard".
