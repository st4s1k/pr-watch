# A rebase that changes no patch keeps its review

Seen 2026-10-02 right after Auto-rebase shipped (v1.53.0): it rebased billing #69 and #62 ("patches unchanged"),
and the watcher's next check saw two pushes ("pushed e3c40d4: private review queued", "pushed 908adf4: …") and started
two full private reviews of identical code (the second was stopped by hand). Every move of main would do this again
for every PR of yours: the token cost the maintainer keeps asking to cut ("code instead of ai, saving the tokens").

Build:
- When pr-watch's own auto-rebase pushes a PR with its patches unchanged (`git range-diff` equal), the private review
  record moves to the new head: same findings and marks (their lines re-anchored by the range-diff), "carried over
  from <old head> after a rebase on <main>" on the card; no event, no private review. The watcher's next check sees
  the head it expects and stays quiet.
- A rebase that changed patches (conflict resolved, check fixed something) is a push as today: a private review after
  the quiet wait, reading only what changed (`git range-diff`) as the item "No approval on a branch that must be
  updated first" does for others' PRs.
- A push by anyone else is unchanged (an event as today), also when its patches happen to be equal.
- The same carry-over for a rebase the author made of another person's PR: when range-diff shows only the base moved
  and the last pass found nothing outstanding, the next pass is the short one (that item) — not a full review.
- Tests (fake gh, real git in a temp repo): auto-rebase with equal patches → no event, no private review, the record's
  head moved with the same findings; changed patches → one private review; someone else's equal push → an event.
