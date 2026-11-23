---
name: the-window-never-waits-whatever-waits-on-github-ji
date: 2026-11-24
section: how-we-build
state: in force
---

# The window never waits: a wait on GitHub, Jira, git or a session shows a marker in its own place (2026-11-24).

Anything the window asks of GitHub, Jira, git or a session shows a marker where its answer will show. Check now is the
model: its "Checking…" stands in the status bar until the answer comes. The marker is a spinner, a dim row or a short line
in the row, button or field that waits, and it says what waits. The rest of the window keeps working. No click, scroll or
tab change waits for an answer, and a press never stops the frame.
- The window draws what it last had at once and shows the marker beside it, as My tickets does (DECISIONS "My tickets shows
  the last list at once, with its time, and updates it in place after the check"). The slow work runs on a thread of its
  own and the answer comes back over a channel.
- A session may take long. It shows its stages (Read, Plan, Build, Test, PR) and never blocks the window.
- A wait with no marker is a bug. A marker shows only while something waits, and a failed wait says so in the same place.

Why: the maintainer, 2026-11-24, asked for a snappy, friendly window. Everything that waits for a reply is hidden behind a
visual element that says so, the way the check is. Sessions may be slow, but their stages show and the window never blocks
on them. The speed itself (how fast a frame draws) is the refactor item "The window draws every frame fast"; this rule is
what the user sees while something is slow. The window does not go through a `prw` command (DECISIONS "The window never
goes through a `prw` command; `prw` commands are for agents"), for the same speed.
