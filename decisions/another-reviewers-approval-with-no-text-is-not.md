---
name: another-reviewers-approval-with-no-text-is-not
date: 2026-10-05
section: product
state: in force
---

# Another reviewer's approval with no text is not news; a pass that ran to its end always records its mark.

An
approval with no text and no inline comments makes no
event, no pass and no "replied" on the card. It is asked once, by the review's id. So does one GitHub dismissed
since. One with text or comments, or a change request, still does (bin/reviews/passmark.py). A pass at a head
already reviewed is for what came since, not a duplicate (start-pass says `since:`). It ends as usual and marks,
also when it found nothing new, so the mark's time moves. `--no-mark` is for an early stop only. End-pass refuses it
with a verdict or a triage note (or the status at step 6). With no verdict at the same head, the mark keeps what the
earlier pass found.
Then (2026-10-22): what lands during a pass is news after it. When a teammate commented, reviewed or resolved a
thread between the pass's start and its end, the mark takes the pass's start (bin/duringpass.py). So the next check
reports it and the recheck runs. With nothing, the mark keeps the end.
Why: seen 2026-10-05 on a Comments-only PR. Another reviewer's bare approval started a second pass, which took the
record of the head for a duplicate and ended with `--no-mark`. The card sat in Your turn with "<them> replied" and
Review now, waiting on nothing. A press would have run a third pass that found nothing again.
