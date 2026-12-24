---
name: settle
description: Settle the topic: check its decision and item, sort its lessons, then hand over, clear and resume. Use on /settle, or when the maintainer's message opens a new topic while the current one is settled.
allowed-tools: Bash(prw writing check *)
metadata:
  skill-docs-version: "7"
---

On 2026-11-01, the maintainer asked to clear by topic lifecycle rather than chat size, saving decisions before clearing. This settles the topic, then /handover saves it, the chat clears by itself and resumes.

A new topic while this one is still open: no /settle (the maintainer, 2026-11-03). Write it as `~/.pr-watch-dev/topics/<name>.md` with "State: open (after <topic>)", their message word for word, and
its pictures copied as /handover does. Say so in one line and go on with the open topic.
A topic that names a block is written "State: open, high (<the block>)" without asking. A block is one of three things. One is an item a runner parked that no runner check brings back. One is a lane that cannot build. One is a red main or a waiting release. The maintainer's word marks one too. A new high topic opens at once, and the previous topic stays open.
Then queue its dig: `prw-dev run dig-add <name> "<what to find>"`, and say in one line that it is queued. The tools runner runs it on Sonnet when the gate is open. It writes the facts, cause, queued items, options, pick and questions in a "## Dig" section at the end of that file, and nowhere else (2026-11-03). Its questions wait for the topic's turn.

Write topic files and the hand-over in programmer shorthand, and keep the maintainer's words verbatim in the topic file and hand-over only, never in repo files (DECISIONS "Text that only sessions read is written in programmer shorthand"). Write DECISIONS and memory lines by the `writing-std` skill, then run `prw writing check` on the new text and fix what it flags.

A topic has two deterministic states (the maintainer, 2026-12-12): `State: asking` (Needs you, waiting on the maintainer's pick or answer, such as groom delete proposals or design quizzes) and `State: open` (Open, an undecided topic or ongoing multi-step investigation). Any other or missing state is reported in Build errors.

Every `State: open` topic needs an active owner, either a queued or running dig or a `Tracks: <item-id1>, <item-id2>` header naming a queued or parked item. A `State: open` topic with neither is reported in Build errors. Finishing a dig moves `State: open` to `State: asking` automatically. When the last tracked item finishes through `queuedir done`, the topic moves from `State: open` to `State: asking` automatically.

Settled topics are deleted outright by `settle save` (no `topics/done/` archival). A picture in `~/.pr-watch-dev/topics/images/` that a spec in `~/.pr-watch-dev/queue/items/` links stays until its item is in `~/.pr-watch-dev/queue/done/`. Git ignores `~/.pr-watch-dev/topics`, so deletion cannot be undone.

0. Settle as soon as the decision is written, before the item is queued. A topic with nothing to queue settles on
   its decision alone. A queueable topic writes its item with the `item` agent and settles in the same reply; the queue
   tracks the build. The hand-over names the agent still running (on 2026-11-13, the maintainer asked to settle queueable topics before queuing too). Multi-step topics stay `State: open`
   until their final item is queued, so benchmark and dig context is not lost.
1. Before deleting a single-item topic (or the final item of a multi-step topic), verify:
   - All builder facts from the topic are in its queued item (`~/.pr-watch-dev/queue/<lane>/` and `items/`).
   - Any rule is in `DECISIONS.md` and `decisions/<name>.md` (or, below the bar at its top, its item's Confirmed line).
   - Any lesson is in `dev/memory/`.
   One missing: say which in one line and stop.
2. Lessons: each mistake of this topic. Seen twice: the highest fix that works (design, types, a lint or hook, a
   test), shown failing on the real past mistake; then `"fix": "check"` and `"by"` its file. Else a DECISIONS or memory
   line: `"fix": "decision"` or `"memory"`, `"by"` that file.
   The save adds a checks.md row only for fix check, or fix memory with by checks.md or no file; others are held
   elsewhere.
3. Run /handover with `"done": true` and the lessons from step 2 in the save, and "Closed: <topic>. Clearing." as the
   last line. `settle save` deletes `~/.pr-watch-dev/topics/<name>.md` outright, writes the hand-over, and the chat clears by itself and resumes.
