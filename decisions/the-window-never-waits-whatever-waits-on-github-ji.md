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
Then (2026-11-24): a press shows its intended state at once, marked pending in its own place. It does not show the last
state with a marker beside it. The first point above holds for a read. A list whose check runs shows the last list with its
time, as My tickets does, because the new list is not known yet. A press knows what it wants. Rebase now makes the card say
"Rebasing…" in the next frame. A repo switch shows on and dim, not off with a spinner. The answer clears the mark. A
failure puts the old state back and says why in the same place. The pending presses live in one place in the window state,
keyed by control and target, and not in each control. A test presses each listed control of "The window's controls list is
its feature map" and checks that its new state shows in the next frame, before any answer.
Why: the maintainer, 2026-11-24, "there is a time delay between intent and action, due to session or network, doesn't
matter, but intent is not represented immediately, having stale state until action from the intent gets applied". A My PRs
card kept saying "behind main, waits for your call" after the maintainer pressed Rebase now. This brings the window in line
with "Every control shows its change on the page at once", which presses did not meet. The item is "A press draws its new
state at once, marked pending in place, until the answer comes".
