---
name: a-pass-stopped-at-its-time-limit-is-tried-once
date: 2026-09-28
section: product
state: in force
---

# A pass that stops is tried once more by itself, never after your Stop, and a second stop shows why each try stopped.

Why: a stopped pass left its PR with no way back but a new event. A pass that hits the limit twice will likely hit it
again, and each try uses usage.
Then (2026-12-06 22:17): a pass that stops for any reason but your Stop is tried once more by itself. After a
second stop the card shows Stopped and names why each try stopped. Why: four passes on ops#286 stopped on
2026-12-06, and its card said only "pushed new commits". On 2026-12-06, on [review-bands-3], the maintainer noted that showing Your turn without a retry failure reason is not enough.
Was: A pass stopped at its time limit is tried once more by itself. A second stop there, or a Stop you press, is not
tried again. Review now on its card, or its next event, starts another.
Then (2026-12-22): its lock stays while the second try waits for a free worker. It comes off when the try waits for the usage reset, the working hours or the next day. Why: a teammate's PR stayed blocked with no review running. The dev chat added this.
Then (2026-12-22): a review whose PR is merged or closed ends at the next check and is not tried again, running or paused. Why: nobody waits for its result, and it held a worker. A PR that is reopened is reviewed as any other.
