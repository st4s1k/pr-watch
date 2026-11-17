---
name: every-queued-item-names-the-decisions-line-it
date: 2026-11-09
section: how-we-build
state: in force
---

# Every queued item names the DECISIONS line it carries out (2026-11-09).

`queue-add` wants a line `Follows: DECISIONS <commit or quoted entry title>` in the item. It refuses an item with no such line, or with a commit or title that `DECISIONS.md` does not hold. A new rule gets its DECISIONS line first, and then the item names it. `--force` still passes, for a fix with no choice in it. The groom flags a queued item with no line and never deletes it.
Why: on 2026-11-09 at 14:52 the dev chat queued a wider guard for the build session, because a command was refused. DECISIONS 73d4f29c0 already said who does it, the card chat. The same mistake happened on 2026-11-03, so the memory rule became a check. The maintainer, 14:53: "the question is how do we not make workarounds/hacks, but plan the right way and queue the fix the right way".
