---
name: an-edit-of-only-the-title-or-description-gets-a
date: 2026-10-03
section: product
state: in force
---

# An edit of only the title or description gets a short pass on the text, not a full review.

Your own PRs only. On
someone else's PR such an edit is no news and starts no pass, as neither holds anything there. The description is not
reviewed and an ask on the title holds nothing. At the head already reviewed, the pass reads the new text against the
review it has. It checks the claims the text makes (tests, commits, the ticket's acceptance criteria). It marks the
findings about the text fixed or open, and adds findings about the text only. The code's findings stay as they are.
One event toward the daily limit. A push still gets a review of its code (a recheck after the first review, above).
That holds also for one that comes before the short pass starts (its queue entry becomes one). It holds for one that
comes after too (self-start refuses it and queues that review in its place). Review now on a PR with nothing queued is
a full review.
Why: on 2026-10-03, 8 full private reviews in one afternoon came from description edits alone, the head unchanged; the
maintainer: "I wish to automate what can be automated" and "be more conservative on the token usage".
