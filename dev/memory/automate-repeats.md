---
name: automate-repeats
description: A step done by hand twice becomes a script (tools folder or a pr-watch command), not more AI turns
metadata:
  type: feedback
---

The maintainer (2026-10-02): "automate as much as possible, if your doing something multiple times, the same thing
with configurable variables, then it can be code instead of ai, saving the tokens".

**Why:** usage is the limit ([[usage-conservative]]); a repeated manual step costs tokens every time, a script once.

**How to apply:** "how's the progress?" → run `dev/board/progress.py` and pass its lines on. A new
queue item → `runner/queue-add.py <name> <item file>` (it computes the place). A mockup → `pictures/mock.py <folder>` (body.html +
extra.css). When a step repeats a second time, write the script first; inside review passes, the same rule made
`start-pass` / `end-pass`. See the tools README.
