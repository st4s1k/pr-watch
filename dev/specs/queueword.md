# "Queue", never "line"

The maintainer (2026-10-01), on the panel's count tile "in line": "in line should be queued"; then (2026-10-02):
"gotta replace line with queue i think everywhere for consistency". This replaces the item "Queued, not in line"
(specs/queuedword.md) and widens it.

Build: every place the user reads "line" for PRs waiting for a review says "queue" instead, and "in line" says
"queued":
- The cards: "Queued · 2nd", "Queued · starts next", "Queued · starts at 08:00", "Queued · waits until you stop
  pushing", "Queued · after the others' reviews"; the In line button reads "Queued"; "waited 18 min, goes first" stays.
- "Review line" (the panel, its heading, links, the tour's stop, the header's count) becomes "Review queue"; its rows
  and empty text ("Nothing queued"); "the line" / "in line" / "first in line" / "behind … in line" in hovers, toasts,
  action answers ("api #199 is first in the queue: …"), notifications, actions.log lines the page shows, Errors
  texts, settings help, README, docs, the tour, What's new texts of this release.
- The menu-bar panel's count tile: "queued".
- Not this word: "line" for a line of text ("one line per PR", "a red line", "a line in actions.log", a code line
  "L88") stays. Code comments and names in config.json and state files do not change. Only user-facing words.
- DECISIONS.md, same commit: one decision "What waits for a review is the queue: "Queued", "Review queue"; never
  "line"", with the maintainer's words; the existing decisions' user-facing quotes of the old words stay as they were
  said.

Tests: no "in line", "Review line", "the line" or "first in line" (any case) left in what the pages render (the
fixture pages, the panel) or in docs/README (a test greps them); the card and panel texts above.
