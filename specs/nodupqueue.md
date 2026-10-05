# No second queue entry for the code a running review already reads

The maintainer (2026-10-02), on the Review queue (My PRs: "billing #62 · Reviewing now · starting · since 18:14"
and under it "1 billing #62 · again after the pass that runs now · private"): "why are duplicate jobs in the queue".
Facts (actions.log, local time): 18:14:57 Review now on #62; 18:15:03 the private review started at 3404c3e
(`self-review/billing/62.start.json`); 18:17:22 the watcher's check saw "pushed 3404c3e: private review queued",
the same head the running pass reads. That entry would be dropped at its start ("already reviewed at 3404c3e"), but
until then it shows as a second job. Also: at 18:19 the running row still said "starting" though the session had been
working for 4 minutes.

Build:
- When the watcher sees a push (or any event) for a PR whose pass runs now, and the running pass's head (its start
  record: `<n>.start.json` for private reviews, the claim/lock head for others' PRs) is the event's head, nothing is
  queued; actions.log says "pushed 3404c3e: the running review already reads it". A push to a newer head than the
  running pass's queues as today ("again after the pass that runs now").
- The Review queue and the card never show a queued row for the head a running pass reads (also for an entry queued
  before this fix).
- The running row's step: a private review shows its step as full passes do, from its own files; if it writes none,
  the row says "reviewing" (never "starting" after its first step). Find why "starting" stayed and fix the source.
- Tests: a push to the head the running pass started at queues nothing; a push to a newer head queues one; the queue
  shows no row for a running pass's head; a running private review's row leaves "starting" at its first step.
