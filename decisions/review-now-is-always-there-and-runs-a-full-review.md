---
name: review-now-is-always-there-and-runs-a-full-review
date: 2026-10-22
section: product
state: in force
---

# Review now is always there and runs a full review, on others' PRs and on yours.

Every PR card (each repo's tab,
All, My PRs, the panel's rows) has Review now while no review of it runs or waits. Then it shows Queued, Go first or
Stop, as before. It is also there on a PR reviewed at its head with nothing new since, while background reviews are
on. In My PRs it is greyed while they are off, its reason on hover. A "Starts by itself" card has none, as before. A
press is a full review, meaning the whole PR and its ticket as a first review (`start-pass --full`). On yours it is
the full private review, the ticket's table made again. On others' PRs the skill's rules for earlier comments stay (a
resolved thread is never raised again, old comments kept honest). On yours, findings marked Done or Not relevant stay
settled. The queue entry keeps "full" through a newer event, Go first and its retry. Go first alone stays a recheck,
as do the passes that start by themselves. It goes ahead of the PRs that only came in, in press order, at any hour. It
is within the size and daily limits and counts toward the daily one. A limit that stops it says so on the card at
once. Before it starts, the start step asks only that the PR is still open and one to review, not that something is
new. A check that finds nothing new keeps it in the queue. Then (2026-10-22): on an opened card of others' PRs the
button says only "Review now", never "· comments only". The words "comments only" show once, in the card's review
line, and its tooltip keeps "Comments only: no approval, no change request". Why: on 2026-10-22, the maintainer chose mockup B
(`~/.pr-watch-dev/mockups/review-band/b.png`). They wanted a review button everywhere on PR cards to run a full review manually. It replaces "Review now follows the rules of an event" (only a PR with something new since its last pass), whose limits stay. They keep automatic review
within a usage plan, and the button is not a way around them.
Then (2026-12-22): the press says which button it was. Review now makes a pass that already waits a full one too, outside the working hours for example. On yours it also beats the recheck after a push and the short passes on an edited text or a changed reference repo. Go first and a drag only move the pass. Why: the button promised a full review and a shorter pass ran.
