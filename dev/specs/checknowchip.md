# Check now: the status says "checking now" at once

The maintainer (2026-10-02), with a screenshot: the button says "Checking…" while the chip next to it still says
"OK · 45 s ago · next in 15 s": "the countdown is still going even I pressed check now". Cause: checkNow()
(dashboard/index.html) marks the chip only when a check already runs (`if (state.watcher.checking) { asked = true;
renderChip(); }`); the "run" action answers only after the whole check, and the reads in between keep the countdown.
This breaks the decision "Every control shows its change on the page at once".

Build: from the press until the answer, the chip (and the panel's status line) say "checking now" with the spinning
ring, the countdown stopped, also across the page's own reads in between (a read that comes back without `checking`
does not bring the countdown back while the press is out). After the answer: the state it carries, as today. The same
for the panel's Check now and for Check now while a check runs ("checking now · again right after", as today).
Tests (pages): press Check now with a slow fake check: the chip says "checking now" at once and after a read in
between; after the answer, "OK · just now" and a fresh countdown; the panel's status line the same.
