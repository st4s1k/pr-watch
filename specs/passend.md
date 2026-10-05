# A finished pass leaves Reviewing now at once

The maintainer (screenshot, PR billing#58): the card said "Reviewing · 2/6 Ticket · reading the ticket" next to
"review done · open for questions until 10:04", while GitHub already showed the green finished lock, its
dismissal and the triage note ("Nothing outstanding").

Cause: the pass ran in under 2 minutes (steps 3 → 6 at once: nothing new to find). The card's band and step came
from the GitHub data of the last check (taken at step 2: `liveLock`, lock step 2). The session's phase was already
"open" (pass ended, `passEndedAt`), so `with_progress` (dashboard/server.py) no longer applied the local status,
and `turn_of` still said "reviewing" from the stale `liveLock`.

Fix:
- A pass of this Mac that ended (phase not "reviewing", `passEndedAt` later than the time of the PR's GitHub data)
  wins over that data: no `liveLock`, no lock step on the card; its band comes from the rest (usually Author's turn,
  or done when approved), and the card keeps the session line ("review done · open for questions until 10:04 ·
  Open terminal · Close").
- The end of a pass asks for a check of that PR right away (as Check now does for one PR, or the next cycle at
  once), so the card's GitHub facts follow within seconds, not an interval later.
- Tests (fake gh, injectable clock): GitHub data from step 2 + a session that ended after it → the card is not in
  Reviewing now and shows no step; the same data with the session still reviewing → the local step (as today);
  the pass end queues a check of that PR.
