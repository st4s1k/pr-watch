---
name: a-background-pass-waits-only-while-the-author-is
date: 2026-09-30
section: product
state: in force
---

# A background pass waits only while the author is working through your comments.

A new PR, or a push, reply
or resolve with none of your comments open, starts at once. It waits while some of your review threads are open
and unanswered, and the author did something in the last `quiet_minutes`. Unanswered means no reply since yours,
not resolved. The default is 5 and 0 means never. It starts once all are answered, after `quiet_minutes` with no new
event, or at 3 × `quiet_minutes`. Review now and the one more try after a time limit do not wait. The daily limit
still counts each event.
Why: the maintainer: "need a smarter debounce, I set it to 0 now cause it kept PRs waiting, debounce only when
there are unaddressed comments"; before, every PR waited 5 min after each event, also a new one. The first wait
came from "is there a way to be more conservative on the token usage?" (three passes in ten minutes on one PR).
