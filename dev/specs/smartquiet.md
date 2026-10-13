# Wait only while the author is working through your comments

The maintainer: "need a smarter debounce, I set it to 0 now cause it kept PRs waiting, debounce only when there are
unaddressed comments for example, if you think there's something better go ahead and improvise".
Today (prwatch.quiet_until, background.py): every queued PR waits auto_review.quiet_minutes (5) after its newest
event, so a new PR or a single push waited 5 minutes for nothing.

## The rule
A queued background pass starts at once, unless the author is in the middle of answering your review:
- **Starts at once:** a new PR; a PR marked ready; a push, reply or resolve when none of your comments on it is
  open; Review now (as today); the one more try after a time limit (as today).
- **Waits** only while some of your review threads on the PR are still open **and unanswered** (no reply from the
  author or anyone but you since your comment, not resolved) and the author did something in the last
  quiet_minutes (push, reply, resolve): they are working through them, one push or answer after another.
- **Stops waiting** as soon as the first of these comes: every one of your open threads has an answer or is resolved
  (the author is done: start now); quiet_minutes with no new event (they stopped); a hard cap of 3 × quiet_minutes
  after the first event of the wait (a steady trickle never holds a PR longer).
- quiet_minutes keeps its meaning and default (5); 0 still means never wait. The maintainer's config has 0 now:
  leave it (their choice); the CHANGELOG line says 5 is the sensible value again with this rule, and Settings'
  help text says when it applies.
- Counting threads: the same data the check already reads (your review threads, isResolved, their comments'
  authors) for that PR; no extra GitHub call per cycle when nothing waits; at most one threads read per waiting
  PR per cycle.

## What the user sees
- The waiting card: "waits: 2 of your 3 comments unanswered · starts by 10:52 at the latest" (the cap or the quiet
  end, whichever is sooner); when the last one is answered it says "Reviewing now" at once (the start step runs at
  the check that sees it, and at once after Check now).
- actions.log: one line when a wait starts ("waits for the author: 2 of 3 comments unanswered") and when it ends
  ("all answered" / "quiet 5 min" / "waited 15 min").

## Tests (fake gh, injectable clock)
New PR → starts at once with quiet_minutes 5; push with no open threads → at once; push with 2 unanswered threads →
waits; the author answers both → starts at the next check; a new event every 4 min → starts at the cap (15 min);
no event for 5 min → starts; quiet_minutes 0 → never waits; Review now → never waits; the card text for each.
DECISIONS: replace "A background pass waits until its PR is quiet" with this rule and the maintainer's words.
