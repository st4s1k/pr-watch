---
name: the-devboard-needs-no-chat-every-fact-shows-on-its
date: 2026-12-01
section: how-we-build
state: in force
---

# The devboard needs no chat: every fact shows on its own card, nothing is sent to a chat, digs are jobs, and any chat in this checkout may ask a quiz (2026-12-01).

The devboard and its runners work with no chat open. A chat is a place to talk, never a part they need.

- Nothing is sent to a chat. `tell.rs` goes. Each fact shows on the card that owns it: flow signals on Errors, health
  problems in the Status popup, groom moves on the Jobs card's Groom row, source changes on Sources.
- `watch.sh` goes. Its checks that the watchdog lacks move into the watchdog's health look. The `prw-dev tray` starts
  a dead watchdog, but never one the maintainer stopped or switched off.
- A dig is a job with a Jobs row (Session, Pause, Run now, model, effort, source), started by the watchdog. It no longer
  runs in the Tools runner between items.
- Any chat in this checkout may ask the maintainer a quiz. The guard's title rule goes.
- A groom cut's Parked row gets Delete, Keep and Later, after a picture.
- The skills and the `item` agent say "the chat", not `pr-watch-dev`.

Why: on 2026-12-01 eight sends were lost with no chat open, digs waited 38 min behind a Tools build, and the
watchdog had no one to start it again. The maintainer wants to talk to the devboard from the developer edition chat in
the app later, so no one chat may be a part of it. The maintainer (18:14): "I wanna decouple this terminal from the
devboard as much as possible". The yes to the four questions of topic devboard-alone came at about 19:10.

Changed 2026-12-02: the devboard gets a side chat, closed by default, with one tab named pr-watch-dev. It reuses the
app's chat code (`crates/features/chat`, the dock in `crates/window`). The board still works with the chat closed, and
nothing is sent to it. Why: the maintainer, 2026-12-02: "can we move this chat as a side chat in devboard? named by
default pr-watch-dev", then "before merging the two, I think it would cost less to add chat there".
