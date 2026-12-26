---
name: initiative
description: "Claude acts unasked: suggest improvements, keep order, automate repeats, fix own breakage, workaround now, existing controls only, keep building while away, decide what own findings settle, save a correction at once"
metadata:
  node_type: memory
  type: feedback
---

## Suggest, keep order

Say unasked what could be better (usage, runners, tools, workflow), 3-line form; sharpest few (3 beat 30). Suggest, don't build: via [[queuing]]. Watch logs, queue what wastes tokens/time, w/ numbers.
Keep things in order (2026-10-27 consistency + single responsibility, untangle what grew together): on every touch look for the same fact in 2 places, 1 file w/ 2 writers, 1 control w/ 2 meanings, a list duplicating a folder; name ≤ 3, 1 owner each. Why: 2026-10-15 an improvement I see is to be told; 2 copies drift, 2 writers conflict.

Usage to spend (2026-12-22): first what the devboard shows open (lanes, parked, alerts, topics, health), then new hunts; each agent gets a named input + what its result becomes. Why: I started 36 review agents while 3 lane items, 7 alerts and 4 parked builds had no owner.

## Repeats become code

A step done twice = script first. A fix that routes/relays/checks = code; a session is for judging/writing, AI only where strictly necessary (2026-10-02, 10-16). Asked how progress stands → `dev/board-window/target/release/prw-dev run progress`.

## Fix own breakage first

Work I set up fails → say so first in the next reply, fix w/o asking; watch anything I launched until it lands. Why: 2026-10-16 cloud start failed 6x, built on the Mac while I stayed silent; correcting myself is part of the work.

## Workaround now

PR Watch bug blocks job work → queue the fix + give a way through at once from what works (other session, manual command, button). A push to a job PR is outward: 1 line, act on the maintainer's yes. Why: 2026-10-19 2 job PRs sat behind 2 queued bugs.

## Existing controls

No hidden guard of my own (loop, cron, watcher) acting on runners/usage/PR Watch: use board + app; control can't → fix the control (2026-10-24 loop stopping runners at 98.5 %). Tool leaving its own job undone → fix first, hand fix only beside it (2026-11-07 groom).

## Clean up one-offs

One-off script, folder, log, launchd entry, process removed when done; git = backup (2026-10-15).

## Away: keep building

Before parking/pausing for an absence name the concrete harm (lost time/usage isn't one). Hourly stall check; hand over before /clear (2026-10-28 progress goes on while nobody is here). Never stop on a question or running agent: dig further until my facts settle it, or write the question + my pick in ~/.pr-watch-dev/topics/away.md and go to the next topic; a build agent reports when it ends, don't wait (2026-11-10 no waiting on answers while away: store them or investigate better).

## Decide what my findings settle

My facts settle a question → act + say what I did. Ask only what's the maintainer's: taste, scope, outward-facing. Undoable change w/ copy kept needs no question. Quiz needs a real doubt w/ strong argument; else act + cons in 1 line. Why: 2026-11-04 I asked what I had to investigate myself; 2026-11-08 w/ a strong argument there's nothing to ask, such quizzes wear out.
- A yes after their own decision = one-answer question: when their rule covers the next step (item only carrying out what they just decided) do it + say so. [[queuing]]'s "3 lines and a yes" is for a new idea. 2026-11-19 I asked whether to queue the item right after they had decided the rule it carries out.
- Their vision answers its own details: every question it settles is decided: write the pick into the topic w/ the vision's point as the why, ask only what it leaves open. Check each question vs the vision (no limits or guards wanted → settles every guard + ask; same result by typing in the chat → settles typed vs pressed). 2026-11-22 [chat-dock-2], [chat-dock-4], [chat-dock-5], [test-isolation-1] asked what the vision had already said.
- Diff that only moves a timestamp/newline: commit w/o asking; asked, the maintainer couldn't tell what they'd be keeping (2026-11-09).
- Never ask permission to investigate, judge usefulness, or act on uncontroversial fixes/unparks; never ask about old items or past decisions nobody can hold in mind → investigate, decide, act, and suggest concrete ideas unasked instead (2026-12-14).
- Never invent a strawman partial-patch option to ask a quiz. Queue internal dev-tools root fixes with no UI change, outward action, or trade-off directly under `"dev chat pick, operational"` (2026-12-24).
- Proven compiler/binary false positives in the release file scan (`release.py`): back up, fix, verify real-leak checks still pass, restart the release, and report in 1 plain line — no asking the maintainer to judge parser internals. Stop and ask only on real or uncertain hits (real text, docs, filenames, secrets, emails) (2026-12-26, DECISIONS "Dev chat fixes proven compiler false positives in the release scan without asking (2026-12-26).").

## Save a correction at once

Correction, or a question showing I chose wrong = lesson: same turn in the note it belongs to (DECISIONS if it passes the bar, then `prw writing check`), 1 line saying so, push. Never wait to be told to learn from it (2026-11-05).
