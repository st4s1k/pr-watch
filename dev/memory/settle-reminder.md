---
name: settle-reminder
description: "clear by topic, not chat size; when a topic settles (decision in DECISIONS.md, item queued, no follow-up), /settle; a new topic while one is open waits in a topic file; the hand-over points at the waiting ones"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 6ac49edd-8dd8-4ab0-a3d7-67c8c4c3ca37
  modified: 2026-11-01T01:33:00.879Z
---

Clear by topic, not by chat size. A topic is settled when its decision is in DECISIONS.md, its item is queued, and the
maintainer's last reply raises nothing more on it. Then /settle writes the hand-over (the topic's own file, paths
only) and clears the chat.

**Why:** the maintainer, 2026-11-01: "we don't need to clear based on chat size, but based on topic lifecycle, then
persist the decisions before clear, and you could memorize to remind me to clear once a decision has been made and an
item has been queued". Not at the queue itself: that night, after By size was queued, they still asked "what about the
build row numbers?".

**How to apply:** run /settle yourself when the maintainer's message opens a new topic (it carries the message into the
fresh chat). When a topic settles with no new one, end with "Settled: <topic>. Time to /settle." The 15 MB size
reminder stays as a backstop.
Related: [[talking-to-the-maintainer]], [[queuing]].

Then (2026-11-02): "make sure to descern new topics by yourself, until I mentioned the word topic, this skill never
triggered, and we covered multiple areas in this chat" (keychain prompt, auto-approve, build lock: three new topics,
no /settle). Since then a UserPromptSubmit hook in .claude/settings.local.json asks the topic question on every message.

Then (2026-11-03): "if I throw in new topics during another topic before settle, just queue them somewhere in a topic
folder file with images if present, and remove after settleled", and "make sure resuming after settle checks pending
topics". So a new topic while one is open waits in `dev/topics/<name>.md` (State: waiting, words word for word,
pictures in dev/topics/images/); /settle comes only once the open topic settles, and its hand-over points at every
waiting file. The steps are in dev/skills/settle/SKILL.md. The hook listing open topics by itself is the tools item
topic-files.
