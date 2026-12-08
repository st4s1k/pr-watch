---
name: least-code-same-features
description: "Least code and moving parts for the same features; cut accidental complexity, never features; say what a proposal adds and deletes; a port lists the old controls first"
metadata:
  type: feedback
---

Judge a design by the code and moving parts it needs for the features it keeps. Features and the big picture stay fixed, accidental complexity shrinks. A radical step is fine if it reaches a simpler place (Brooks, essential vs accidental). Never cut a feature just to cut code.

**Why:** 2026-10-29 "I like deleting code more than adding ... less code doesn't mean less features".

**How:**
- A proposal says what it adds and deletes, with numbers, and shows the features stay. The in-page terminal gave way to `prw attach`, minus 492 KB of xterm.js.
- A scope line ("one job") is no licence to cut the ways to reach that job. Test a cut against "does it make them switch context, or lose the app's first reason". Chats and reviews stayed (2026-10-30, DECISIONS "PR Watch is one developer's tool").
- A screen that replaces another lists the old controls first and tries each in the running app (egui board round 3 lost four, 2026-10-29). When they want the old look, port how it was made, not a frozen copy (2026-11-04 SVG).
- Name a thing by what it is. When a name cannot stay true, change the design so it can, never a catch-all word (2026-11-04, one session for build).
- A feature for ticket sessions is built apart, see [[dev-chat-role]].
- A change that takes away an actor, such as the chat, lists each mark that only this actor moved. Each mark gets a new owner. On 2026-12-08 Health showed two watchdog lines from Sunday as true. Only `/progress` moved `.progress-seen`, and after "The devboard needs no chat" no chat ran it. A port keeps a limit only with its reason. The Rust port copied a cut at 120 characters, which hid "left for the maintainer".
