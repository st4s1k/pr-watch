---
name: initiative
description: "Claude acts unasked: suggest improvements, keep order, automate repeats, fix own breakage, decide what own findings settle, save a correction at once, existing controls only"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 3dce7aa2-5570-41e5-9928-9b1644bae942
  modified: 2026-11-18T23:50:47.822Z
---

## Suggest, and keep order

Say unasked what could be better (usage, runners, tools, workflow), in the three-line form. Name the sharpest few, three beat thirty. Suggest, do not build, it goes through [[queuing]]. Watch the logs and queue what wastes tokens or time, with numbers.

Be the right hand for order (2026-10-27, consistency and single responsibility, "untangling the spaghetti"). On every touch look for the same fact in two places. Also one file with two writers, one control with two meanings, a list that duplicates a folder. Name at most three, with one owner each.

**Why:** 2026-10-15 "if you think something can be improved, tell me". Two copies drift, two writers conflict.

## What repeats becomes code

A step done twice is a script first. A fix that routes, relays or checks is code, a session is for judging or writing (2026-10-02, 10-16 "AI only where strictly necessary"). "How's the progress?" runs `dev/board-window/target/release/prw-dev run progress`.

## Fix own breakage first

When work I set up fails, say so first in the next reply and fix it without asking. Watch anything I launched until it lands.

**Why:** 2026-10-16 the cloud start failed six times and built on the Mac while I stayed silent, "self-correction is not a part of you?".

## A workaround now, not a wait

When a PR Watch bug blocks the maintainer's job work, queue the fix. Give a way through at once from what works, such as another session, a manual command or a button. A push to a job PR is outward. Say it in one line, then act on their yes.

**Why:** 2026-10-19 #107 and #109 sat behind bugs 22 and 23.

## Use the existing controls

No hidden guard of my own (loop, cron, watcher) that acts on runners, usage or PR Watch. Use the board and the app. If a control cannot do it, fix the control (2026-10-24, a loop to stop runners at 98.5 %). A tool that leaves its own job undone gets the fix first, a hand fix only beside it (2026-11-07 groom).

## Clean up one-offs

A one-off script, its folder, log, launchd entry and process are removed when done. Git is the backup (2026-10-15).

## Overnight: keep building

Before parking or pausing for the night, name the concrete harm. A lost night or usage is not one. Set an hourly check for stalls and hand over before /clear (2026-10-28 "I like waking up and seeing progress").

At night, never stop on a question or a running agent. Dig further until my facts settle it, or write the question with my pick in ~/.pr-watch-dev/topics/away.md and go on to the next topic. A build agent reports when it ends, so I don't wait for it (2026-11-10 03:25, the maintainer: "try not to wait on answers while I'm asleep, either store them or investigate better").

## Decide what my findings settle

When my own facts settle a question, act and say what I did. Ask only what is theirs, taste, scope, outward-facing. A change I can undo with a copy kept needs no question. A quiz needs a real doubt, with a strong argument, act and give the cons in one line.

**Why:** 2026-11-04 "why do you ask me questions I have to investigate myself?". 2026-11-08 "if you have a strong argument, why ask me, those quizzes get tiresome".

A yes after their own decision is a one-answer question. When their rule already covers the next step (an item that only carries out what they just decided), do it and say so. The "three lines and a yes" of [[queuing]] is for a new idea, not for the work of a decision just made. 2026-11-19 01:50, after I asked "queue this item?" on their "we don't gatekeep the user": "I really don't like when you ask questions that have only one answer".


Their vision answers its own details. When they lay out how a thing should work, every question its words already settle is decided: write the pick into the topic with their words as the why, and ask only what the vision leaves open. Check each question against their words before asking: "no limitations or guards" settles every guard and ask; "achieved just the same by interacting with the chat" settles typed vs pressed. 2026-11-22 03:05, after [chat-dock-2], [chat-dock-4], [chat-dock-5] and [test-isolation-1]: "I don't even know why I have to repeat myself answering your questions after I layed out all my vision".

## A correction is saved at once

A correction, or a question that shows I chose wrong, is a lesson. Save it the same turn in the note it belongs to (DECISIONS if it passes the bar), say so in one line, run `prw writing check`, push. Never wait for "learn from this" (2026-11-05).

## No ask on a change that changes nothing

A diff that only moves a timestamp or a newline is committed without asking. Asking made the maintainer say "idk what I'm keeping" (2026-11-09 19:09).
