---
name: least-code-same-features
description: "Least code + moving parts for the same features; cut accidental complexity, never features; say what a proposal adds/deletes; a port lists old controls first (press test per control); removing an actor lists its marks"
metadata:
  type: feedback
---

Judge a design by code + moving parts for the features it keeps. Features + big picture fixed, accidental complexity shrinks; radical step ok if it reaches a simpler place (Brooks, essential vs accidental). Never cut a feature just to cut code.
Why: 2026-10-29 "I like deleting code more than adding ... less code doesn't mean less features".
How:
- Proposal says what it adds + deletes w/ numbers, shows features stay (in-page terminal → `prw attach`, −492 KB xterm.js).
- A scope line ("one job") ≠ licence to cut ways to reach that job; test a cut: "does it make them switch context, or lose the app's first reason". Chats + reviews stayed (2026-10-30, DECISIONS "PR Watch is one developer's tool").
- Screen replacing another: list old controls first, try each in the running app (egui board round 3 lost 4, 2026-10-29); a port keeps every control, also one shown in a single state; the controls list names each w/ a press test (`crates/window/tests/controls/list.rs`). Rust port dropped kind_of() → 5 Settings rows read by no session. egui move (a00adbe50c) lost "open the chat" link on My tickets, chat card's press stopped there → 2026-12-08 no button opened New ticket chat of 18:10. Want the old look → port how it was made, not a frozen copy (2026-11-04 SVG).
- Name a thing by what it is; name can't stay true → change the design, never a catch-all word (2026-11-04 1 session for build).
- Feature for ticket sessions built apart, see [[dev-chat-role]].
- Change taking away an actor (e.g. the chat) lists each mark only this actor moved; each gets a new owner. 2026-12-08 Health showed 2 watchdog lines from Sunday as true: only `/progress` moved `.progress-seen`, no chat runs it since "The devboard needs no chat". A port keeps a limit only w/ its reason: Rust port copied a cut at 120 chars, hid "left for the maintainer".
