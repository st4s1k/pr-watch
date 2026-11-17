---
name: a-pr-of-yours-is-queued-by-the-check-that-sees-it
date: 2026-10-06
section: product
state: in force
---

# A PR of yours is queued by the check that sees it, the one that read its card.

The check hands a new PR or a push
of yours to its decision right after it wrote the cards. The decision is `mineevent.seen`, once per head, with the
same switches, limits and wait. The dashboard queues nothing (one reader of GitHub, above). Not while shut down. Until
then its card says "Starts by itself", with no Review now. Pushes into an entry already queued count once against the
daily limit. They make one pass.
Why: the maintainer: "there was a review now button, so why didn't it autoreview? why do I have to do it manually?"
(the page showed Review now for minutes before the watcher's check saw the new PR); the page now shows only what the
check saw.
