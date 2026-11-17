---
name: new-prs-of-yours-start-with-fix-and-push-off-on-at
date: 2026-10-13
section: product
state: in force
---

# New PRs of yours start with Fix and Push off, on at first sight when their ticket was started Fully automatic.

A
PR of yours first seen at a check takes the choice of its ticket's PR Watch session. The code is bin/threadcarry.py
`forget`, bin/tickets/ticketauto.py and bin/myprs/autofix.py `meet`. That choice is Start's dialog, below. It is
`full` on the story's record in `starts.json`, found by the repo and the key its branch or title names. If the
choice is Fully automatic, its Auto-fix and Auto-push are on. Its findings, comments and failing checks reach its
session with nobody pressing anything, in a fix session at once (bin/fixsession.py). Else, and for a PR with no
ticket, both are off and its card shows both switches for you to turn on. A PR turned off by hand stays off. The PRs
open at the first check after an update are not new, so they keep what they had. `auto_fix.new_prs` (Settings ›
Automation) is gone; Enable Auto-fix is on by default.
Why: the maintainer (2026-10-13): "as soon as a ticket is assigned to me, my tickets flow enabled starts
everything, with auto fix on that pr enabled, as opposed to disabled by default", "consistency and congruency is
key, take from ticket workflow the inspiration and make it automated". Then (2026-10-20) came #110 (API-4817,
started from My tickets). Its Auto-fix was off with no switch on its card, and its handed rebase waited all night:
"if I start a ticket auto flow, autofix should be on by default without any delay or restriction", "I check on found
bugs and decide if I want to enable the autofix, but I still want to be able to enable the fully automated flow
somehow", "full auto only for the ticket impl", "maybe a dialog?", "the dialog looks good". So the choice is made at
Start, and every other new PR waits for you.
Then (2026-11-03): in Rust the top Fully automatic switch stays each new ticket's default. It is `tickets.auto_full`,
off by default, set by the Then of 2026-10-23 in "Start on a ticket". A ticket follows it until its own choice is
set, and its own choice wins. The Rust app had read no switch and set every ticket on. Why: the maintainer, quiz
2026-11-03 about 12:05: "Each ticket's default".
