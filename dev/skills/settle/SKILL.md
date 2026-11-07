---
name: settle
description: Settle the topic: check its decision and item, sort its lessons, save the hand-over, clear and resume. Use on /settle, or when the maintainer's message opens a new topic while the current one is settled.
allowed-tools: Bash(dev/board-window/target/release/prw-dev settle save *) Bash(prw writing check *)
metadata:
  skill-docs-version: "7"
---

The maintainer (2026-11-01): "we don't need to clear based on chat size, but based on topic lifecycle, then persist the
decisions before clear". This saves the topic, then the chat clears by itself and resumes.

A new topic while this one is still open: no /settle (the maintainer, 2026-11-03). Write it as `dev/topics/<name>.md` with "State: waiting (after <topic>)", their message word for word, and
its pictures copied as in step 3. Say so in one line and go on with the open topic.
Then write the four type files `.claude/agents/<name> (<job>).md` named (dig), (build), (queue) and (mock), each dev/agents/<job>.md with only `name:` changed; a topic name is 18 characters at most and start the dig as that type with the maintainer's next message; at the save, delete the topic's files there. It writes the facts, cause, queued items, options, pick
and questions in a "## Dig" section at the end of that file, and nowhere else (2026-11-03). Its questions wait for the
topic's turn. Before the save in step 4, wait for the digs still running.

Write every text you save (topic files, DECISIONS and memory lines) by the `writing-std` skill, then run `prw writing check` on the new text and fix what it flags.

First, delete every settled or closed topic whose file has not changed for over a day: `dev/topics/<name>.md`, its
pictures `dev/topics/images/<name>-*` and its types `.claude/agents/<name> (*).md`. Follow-up topics stay. Git ignores
`dev/topics`, so this cannot be undone. The maintainer, 2026-11-07 23:52, "yes" to "more than a day old topics
deleted", with "a bit of a buffer".

1. The topic's decision is a line in DECISIONS.md (or, below the bar at its top, its item's Confirmed line) and its
   item is in `dev/queue/<lane>/` (grep both). One missing: say which in one line and stop.
2. Lessons: each mistake of this topic. Seen twice: the highest fix that works (design, types, a lint or hook, a
   test), shown failing on the real past mistake; then `"fix": "check"` and `"by"` its file. Else a DECISIONS or memory
   line: `"fix": "decision"` or `"memory"`, `"by"` that file.
3. The topic's file `dev/topics/<name>.md` (make the folder if it is not there): a header (name, one line, state,
   opened), then the notes. Pictures: a session's pasted images stay in its own folder, which the session after the
   clear cannot find. Copy each image the topic or the carried message still needs from `images/<N>.png` beside the
   session's scratchpad folder to `dev/topics/images/<topic>-<N>.png` (git ignores it; a message carried again under another topic needs a copy under that topic's name), and put that path in `points` (save refuses a carried "[Image #N]" without it). Finished: `"done": true` (save moves it to `dev/topics/done/`; then point at the
   DECISIONS line and the items, not at it).
4. Save:

   ```
   dev/board-window/target/release/prw-dev settle save dev <<'JSON'
   {"topic": "<name>", "done": false, "points": ["DECISIONS.md:<line>", "dev/topics/<name>.md"],
    "carried": "", "from": "", "lessons": [{"rule": "...", "seen": 1, "fix": "memory", "by": "dev/memory/<note>.md",
    "mistake": "..."}]}
   JSON
   ```

   Points are paths only (`path`, `path:line` or `path#anchor`, from the repo's top), never copied text. On a new
   topic, `carried` is the maintainer's message word for word; do not answer it here. Waiting topics (`dev/topics/*.md`
   with "State: waiting"): put each file in `points`, oldest first. With no new message, set `from` to the oldest
   waiting topic, but a waiting topic that holds up the maintainer's job PRs goes first (`dev/memory/job-first.md`),
   and `carried` to its message, so the resume takes it up (the maintainer, 2026-11-03). Copy its
   pictures as `dev/topics/images/<from>-<N>.png`, named for that topic, not this one (2026-11-05: a carried
   "[Image #5]" kept under the settling topic's name looked like a new picture). The hand-over then says "No new
   message" and names the topic. With no waiting topic, leave both empty. A refusal names what to fix: fix it and save again.
5. Last line: "Settled: <topic>. Clearing." The settle mod clears the chat and sends resume; the resume after it answers the carried
   message, then takes the waiting topics in order: set the next one's state to open when it starts.
   Before answering it, read `git log --since='<its Opened time>' origin/main`. Work already built makes it settled at
   once (on 2026-11-07 board-update-notes had shipped on 2026-11-05 and still said waiting).
   A waiting topic the maintainer takes up out of turn is set open at once. The topic open before it goes back to
   waiting, so the save's check sees it. On 2026-11-06 review-card-look was built at 13:58 and still said waiting.
