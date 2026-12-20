---
name: the-review-lock-shows-its-six-steps-as-rows-from
date: 2026-11-04
section: how-we-build
state: in force
---

# The review lock shows its six steps as rows from step 1 (2026-11-04).

One row per step holds its bar, its name
and one line of what it does. A skipped step says why. The horizontal stepper and the numbered list in the fold go.
This is a Then on the entries "The lock shows the review's questions, its broad search and its limits" and "The
review session's words are prw's". Line 1, `Waiting for` and `Updated`
stay, because `bin/cardread.py` reads them. Step 6 says "gives its verdict" in place of "approves or asks for
changes". Rust item review-steps-as-rows, queued in the Rust lane now and not in `later/`. Why: on 2026-11-03, the maintainer asked to show how reviews work as soon as the progress message appears. On 2026-11-04, they picked option B and queued it right away in the Rust lane. Then (2026-11-09 12:50) the stepper comes back across the top.
Under it, an open fold "How this review works" holds the numbered list of the six steps. A skipped step keeps
"skipped (why)" in its item. Ticket's two lines are plain continuation lines under item 2, with no math. No lock
body holds a macro GitHub refuses, such as `\phantom`. Why: new locks showed "The following macros are not allowed:
phantom" on orders#188. At 12:40, the maintainer picked mockup A of 2026-11-04 with an open fold (topic phantom-macro).
Then (2026-11-09 18:02, dev chat pick, the maintainer away). While the review runs, How is open and the checked
fold is closed. Once it has ended with a list, "What the review checked" is open and How is closed. With nothing
checked, How stays open. Why: the maintainer, 17:47, asked How to close once the checked list shows (topic
review-spoilers, mockup option A).
