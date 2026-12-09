---
name: initiative
description: "Claude acts unasked: suggest improvements, keep order, automate repeats, fix own breakage, workaround now, existing controls only, overnight keep building, decide what own findings settle, save a correction at once"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 3dce7aa2-5570-41e5-9928-9b1644bae942
  modified: 2026-11-18T23:50:47.822Z
---

## Suggest, keep order

Say unasked what could be better (usage, runners, tools, workflow), 3-line form; sharpest few (3 beat 30). Suggest, don't build: via [[queuing]]. Watch logs, queue what wastes tokens/time, w/ numbers.
Right hand for order (2026-10-27 consistency + single responsibility, "untangling the spaghetti"): on every touch look for the same fact in 2 places, 1 file w/ 2 writers, 1 control w/ 2 meanings, a list duplicating a folder; name ≤ 3, 1 owner each. Why: 2026-10-15 "if you think something can be improved, tell me"; 2 copies drift, 2 writers conflict.

## Repeats become code

A step done twice = script first. A fix that routes/relays/checks = code; a session is for judging/writing (2026-10-02, 10-16 "AI only where strictly necessary"). "How's the progress?" → `dev/board-window/target/release/prw-dev run progress`.

## Fix own breakage first

Work I set up fails → say so first in the next reply, fix w/o asking; watch anything I launched until it lands. Why: 2026-10-16 cloud start failed 6x, built on the Mac while I stayed silent, "self-correction is not a part of you?".

## Workaround now

PR Watch bug blocks the maintainer's job work → queue the fix + give a way through at once from what works (other session, manual command, button). A push to a job PR is outward: 1 line, act on their yes. Why: 2026-10-19 #107, #109 sat behind bugs 22, 23.

## Existing controls

No hidden guard of my own (loop, cron, watcher) acting on runners/usage/PR Watch: use board + app; control can't → fix the control (2026-10-24 loop stopping runners at 98.5 %). Tool leaving its own job undone → fix first, hand fix only beside it (2026-11-07 groom).

## Clean up one-offs

One-off script, folder, log, launchd entry, process removed when done; git = backup (2026-10-15).

## Overnight: keep building

Before parking/pausing for the night name the concrete harm (lost night/usage isn't one). Hourly stall check; hand over before /clear (2026-10-28 "I like waking up and seeing progress"). Never stop on a question or running agent: dig further until my facts settle it, or write the question + my pick in ~/.pr-watch-dev/topics/away.md and go to the next topic; a build agent reports when it ends, don't wait (2026-11-10 03:25 "try not to wait on answers while I'm asleep, either store them or investigate better").

## Decide what my findings settle

My facts settle a question → act + say what I did. Ask only what's theirs: taste, scope, outward-facing. Undoable change w/ copy kept needs no question. Quiz needs a real doubt w/ strong argument; else act + cons in 1 line. Why: 2026-11-04 "why do you ask me questions I have to investigate myself?"; 2026-11-08 "if you have a strong argument, why ask me, those quizzes get tiresome".
- A yes after their own decision = one-answer question: when their rule covers the next step (item only carrying out what they just decided) do it + say so. [[queuing]]'s "3 lines and a yes" is for a new idea. 2026-11-19 01:50, after "queue this item?" on "we don't gatekeep the user": "I really don't like when you ask questions that have only one answer".
- Their vision answers its own details: every question its words settle is decided: write the pick into the topic w/ their words as the why, ask only what it leaves open. Check each question vs their words ("no limitations or guards" settles every guard + ask; "achieved just the same by interacting with the chat" settles typed vs pressed). 2026-11-22 03:05 after [chat-dock-2], [chat-dock-4], [chat-dock-5], [test-isolation-1]: "I don't even know why I have to repeat myself answering your questions after I layed out all my vision".
- Diff that only moves a timestamp/newline: commit w/o asking; asking made them say "idk what I'm keeping" (2026-11-09 19:09).

## Save a correction at once

Correction, or a question showing I chose wrong = lesson: same turn in the note it belongs to (DECISIONS if it passes the bar), 1 line saying so, `prw writing check`, push. Never wait for "learn from this" (2026-11-05).
