---
name: every-message-to-a-session-goes-through-one-door
date: 2026-10-27
section: how-we-build
state: in force
---

# Every message to a session goes through one door, `reviews.tell` (`bin/reviews/tell.py`) (2026-10-27).

It picks
the way by the session's state. The way is the messenger when the session takes messages. It is the window when the
session waits at its prompt and takes none. Those are a pause's "go on", a dev session given back, the nudge to keep
going, your session's message to the review. It is "not reached" when no process of it runs. Each message carries a
mark. One that is in the session's log, or was sent with no answer in time, is not sent again. One line in
`actions.log` says what, to whom, how and the result. `tests/test_layers.py` fails any `messenger.send`,
`messages.send`, `reviews.send` or `paneinput.type_into` outside the door and `bin/core/`. The maintainer approved queuing the change whole.
