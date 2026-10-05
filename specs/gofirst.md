# A PR in line can be sent to the front

The maintainer (2026-10-01), on billing #66 waiting 28 min under "review: next in the background": "do you see a
button there saying review now?". There is none: a PR already in line shows no Review now (`reviewNowButton` hides it
unless the wait is for the hours or the author), and `background.py review-now` answers "billing #66 is in line
already" without moving it. So nothing on the page (or the command line) can move a waiting PR up.

Build:
- A card in line (the others' PRs and My PRs alike) keeps a button: **Go first** (hover: "Review this one next,
  ahead of the others in line"). It marks the entry as asked (as Review now does), so it goes ahead of the ones that
  only came in; several in press order; it starts at once when a slot is free. The running pass is never stopped.
- `background.py review-now` / `review-mine` on a PR in line do the same, and say "moved to the front" instead of
  "in line already".
- The card's line after it: "next in the background · you sent it to the front".
- The review line panel (when built) has the same button per row.
- Tests: two in line, Go first on the second: it starts first; the command on a PR in line moves it; a running pass
  is not stopped; the button shows on a queued card, not on a running one.
