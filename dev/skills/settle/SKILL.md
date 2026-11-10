---
name: settle
description: Settle the topic: check its decision and item, sort its lessons, then hand over, clear and resume. Use on /settle, or when the maintainer's message opens a new topic while the current one is settled.
allowed-tools: Bash(prw writing check *)
metadata:
  skill-docs-version: "7"
---

The maintainer (2026-11-01): "we don't need to clear based on chat size, but based on topic lifecycle, then persist the
decisions before clear". This settles the topic, then /handover saves it, the chat clears by itself and resumes.

A new topic while this one is still open: no /settle (the maintainer, 2026-11-03). Write it as `dev/topics/<name>.md` with "State: waiting (after <topic>)", their message word for word, and
its pictures copied as /handover does. Say so in one line and go on with the open topic.
Then start its dig at once on Fable 5.2: send its brief with SendMessage to an idle Fable 5.2 tab the maintainer opened (ListAgents), asking it to work as the `dig` agent file says. None idle: `tmux new -d -s dig-<name> "claude --model claude-fable-5-2 --agent dig --permission-mode auto -n dig-<name> <brief>"`. The Agent tool runs `fable` as 5.1 (the maintainer, 2026-11-10). It writes the facts, cause, queued items, options, pick
and questions in a "## Dig" section at the end of that file, and nowhere else (2026-11-03). Its questions wait for the
topic's turn. Before running /handover, wait for the digs still running.

Write every text you save (topic files, DECISIONS and memory lines) by the `writing-std` skill, then run `prw writing check` on the new text and fix what it flags.

First, delete every settled or closed topic whose file has not changed for over a day: `dev/topics/<name>.md`, its
pictures `dev/topics/images/<name>-*`. Follow-up topics stay. Git ignores
`dev/topics`, so this cannot be undone. The maintainer, 2026-11-07 23:52, "yes" to "more than a day old topics
deleted", with "a bit of a buffer".

1. The topic's decision is a line in DECISIONS.md (or, below the bar at its top, its item's Confirmed line) and its
   item is in `dev/queue/<lane>/` (grep both). One missing: say which in one line and stop.
2. Lessons: each mistake of this topic. Seen twice: the highest fix that works (design, types, a lint or hook, a
   test), shown failing on the real past mistake; then `"fix": "check"` and `"by"` its file. Else a DECISIONS or memory
   line: `"fix": "decision"` or `"memory"`, `"by"` that file.
3. Mark the topic done: its state in `dev/topics/<name>.md` says settled.
4. Run /handover with `"done": true` and the lessons from step 2 in the save, and "Settled: <topic>. Clearing." as the
   last line. It writes the file and the pictures, saves, and the chat clears by itself and resumes.
