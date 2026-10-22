---
name: automate-repeats
description: What can be automated is automated; AI only where strictly necessary. A step done twice by hand becomes a script
metadata:
  type: feedback
---

The maintainer (2026-10-02): "automate as much as possible, if your doing something multiple times, the same thing
with configurable variables, then it can be code instead of ai, saving the tokens".

**Why:** usage is the limit ([[usage-conservative]]); a repeated manual step costs tokens every time, a script once.

**How to apply:** "how's the progress?" → run `dev/run-queue.sh progress` and pass its lines on. A new
queue item → `dev/run-queue.sh queue-add <name> <item file>` (it computes the place). A mockup → `pictures/mock.py <folder>` (body.html +
extra.css). When a step repeats a second time, write the script first; inside review passes, the same rule made
`start-pass` / `end-pass`. See the tools README.

Reminder (2026-10-16, as a general rule): "what can be automated should be automated, AI only where strictly
necessary". Applies to PR Watch's design too: a fix that routes, relays or checks is code; a session is used only for
judging or writing. Example: a review's flow problem goes into a record by `pr-watch-ctl.sh report`, not relayed by
hand through two sessions' messages.
