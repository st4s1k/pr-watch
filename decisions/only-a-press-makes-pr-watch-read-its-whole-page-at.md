---
name: only-a-press-makes-pr-watch-read-its-whole-page-at
date: 2026-12-21
section: how-we-build
state: in force
---

# Only a press makes PR Watch read its whole page at once; its own background writes wait for the page reader's next look (2026-12-21).

Dev chat pick while the maintainer was away, 2026-12-21.

A write that follows a press of yours asks for one full page read at once, whether the window is in view or not. A write by the app's own background work asks for none. The page reader sees such a write at its own next look and reads the page then. It looks at the database every 200 ms. In view, it reads after 250 ms with no further change, and at the latest after 2 s. Out of sight, the read waits until you look at the window again. The menu bar icon gets a small read of its own 30 s after the change. A background write that changes no row is read by nobody.

Background work today: the History fold's read while it is open, every 10 s. The Tickets tab's timed read, every 60 s while a Jira login exists. The note that a page read writes about itself. The answer to a command typed in a terminal. In the chat, the chips kept after the model answered. In the chat too, the end of a sent message's queued typing.

Why: 10 places that were no press asked for a full page read at once, some when nothing had been written. With the History fold open, that was a full page read every 10 s of a page that had not changed. One page read cost 0.3 to 0.5 s of CPU in a profile of the release before 2026-12-21. "Push, not poll: the pages and the app hear each change from one event stream." already forbids a file whose read announces the next read. A page read that asks for the next page read is the same loop.

How: new code writes the quiet way, unless a press of yours starts that write in the same moment. "Every control shows its change on the page at once" still holds: a press stays loud.

Downside, both taken: out of sight, the menu bar icon shows the result of a terminal command up to 30 s later. In view, the chat's kept chips and the sent state show 0.25 to 0.45 s later. They show up to 2 s later when a quiet read ran just before.
