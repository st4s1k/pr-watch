---
name: send-to-my-session-on-a-my-prs-finding-tells-the
date: 2026-10-06
section: product
state: in force
---

# Send to my session on a My PRs finding tells the PR's ticket's session; a finding told has an owner and a clock.

Next
to Copy as prompt (Send all to my session next to Copy all as prompt), on the Mac only. The findings go to the PR's
ticket's session (the rule above) at once, by id, in the words of Copy as prompt. They come with the commands that
answer them. It also does so with the PR's Auto-fix off (a press is yours; the session lists them and asks you before
it changes anything). A finding told shows its owner under it, "Sent to API-12 at 20:58", muted, until the session
answers it (ack, "API-12 is on it · 3 min"; not-mine; a reply). No answer in 10 min gets one reminder, and in 20 it
turns red (the protocol above). With the PR's Auto-fix on, a finding told by itself has no Send button meanwhile. A
press sends nothing ("Already with your session since 20:58"). Send all sends only the others, and is gone while every
open finding waits so.
Why: on 2026-10-06, the maintainer approved queuing the rename from Send to channel to Send to my session. Earlier, they asked for Send to channel near Copy as prompt in My PRs. They also questioned always pressing Send all to channel with Auto-fix on and graying it out based on what the channel held. A channel opened by itself held f1, the card still offered Send, and a press sent f1 a second
time. With Auto-fix off, there is no automatic messaging and a press is yours. Then (2026-10-08), the maintainer approved the mockup. In it
every open item says who is on it and since when, and an answer 20 min late turns red.
While a story builds by itself, the PR's session is its own fix session. Send goes there when one runs (the rule "In
the automatic flow each PR gets a fix session of its own").
