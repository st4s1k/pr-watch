---
name: settle
description: Settle the topic: check its decision and item, sort its lessons, then hand over, clear and resume. Use on /settle, or when the maintainer's message opens a new topic while the current one is settled.
allowed-tools: Bash(prw writing check *)
metadata:
  skill-docs-version: "7"
---

The maintainer (2026-11-01): "we don't need to clear based on chat size, but based on topic lifecycle, then persist the
decisions before clear". This settles the topic, then /handover saves it, the chat clears by itself and resumes.

A new topic while this one is still open: no /settle (the maintainer, 2026-11-03). Write it as `~/.pr-watch-dev/topics/<name>.md` with "State: waiting (after <topic>)", their message word for word, and
its pictures copied as /handover does. Say so in one line and go on with the open topic.
A topic that names a block is written "State: waiting, high (<the block>)" without asking. A block is one of three things. One is an item a runner parked that no runner check brings back. One is a lane that cannot build. One is a red main or a waiting release. The maintainer's word marks one too. A new high topic opens at once, and the open topic goes back to waiting. The high word stays on the State line when the topic settles.
Then queue its dig: `prw-dev run dig-add <name> "<what to find>"`, and say in one line that it is queued. The tools runner runs it on Sonnet when the gate is open. It writes the facts, cause, queued items, options, pick and questions in a "## Dig" section at the end of that file, and nowhere else (2026-11-03). Its questions wait for the topic's turn.

Write topic files and the hand-over in programmer shorthand, and keep the maintainer's words verbatim (DECISIONS "Text that only sessions read is written in programmer shorthand"). Write DECISIONS and memory lines by the `writing-std` skill, then run `prw writing check` on the new text and fix what it flags.

A topic's states are open, asking, digging, waiting, settled and closed (the maintainer, 2026-11-19, topics-1). Asking means
the topic waits for the maintainer, for a question, a pick or a yes on a picture (2026-11-19, topics-tree). Settled means the
fix is picked and the item queued or built. Closed means this skill ran on it.

First, delete every closed topic whose file has not changed for over a day: `~/.pr-watch-dev/topics/done/<name>.md`, its
pictures `~/.pr-watch-dev/topics/images/<name>-*`. Follow-up topics stay. A picture that a spec in
`~/.pr-watch-dev/queue/items/` links stays until its item is in `~/.pr-watch-dev/queue/done/`. On 2026-12-06 twelve
built items had lost their linked pictures, and the next sweep was to remove the mockup of a waiting item. Git ignores
`~/.pr-watch-dev/topics`, so this cannot be undone. The maintainer, 2026-11-07 23:52, "yes" to "more than a day old topics
deleted", with "a bit of a buffer".

0. Settle as soon as the decision is written, before the item is queued. A topic with nothing to queue settles on
   its decision alone. A queueable topic writes its item with the `item` agent and settles in the same reply; the queue
   tracks the build. The hand-over names the agent still running (the maintainer, 2026-11-13 03:30: "maybe you should
   settle a topic before queueing it as well, if it is queueable, some are not"). The settle mod runs /settle for a
   settled topic at the dev chat's next reply end; the chat still runs it at once when it can.
1. The topic's decision is a line in DECISIONS.md (or, below the bar at its top, its item's Confirmed line) and its
   item is in `~/.pr-watch-dev/queue/<lane>/` (grep both). One missing: say which in one line and stop.
2. Lessons: each mistake of this topic. Seen twice: the highest fix that works (design, types, a lint or hook, a
   test), shown failing on the real past mistake; then `"fix": "check"` and `"by"` its file. Else a DECISIONS or memory
   line: `"fix": "decision"` or `"memory"`, `"by"` that file.
   The save adds a checks.md row only for fix check, or fix memory with by checks.md or no file; others are held
   elsewhere.
3. Mark the topic done: its state in `~/.pr-watch-dev/topics/<name>.md` says closed (keep ", high (…)" after the word).
4. Run /handover with `"done": true` and the lessons from step 2 in the save, and "Closed: <topic>. Clearing." as the
   last line. It writes the file and the pictures, saves, and the chat clears by itself and resumes.
