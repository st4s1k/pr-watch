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
fresh chat). When a topic settles, I run /settle myself at once. The 15 MB size
reminder stays as a backstop.
Related: [[talking-to-the-maintainer]], [[queuing]].

Then (2026-11-02): "make sure to descern new topics by yourself, until I mentioned the word topic, this skill never
triggered, and we covered multiple areas in this chat" (keychain prompt, auto-approve, build lock: three new topics,
no /settle). Since then a UserPromptSubmit hook in .claude/settings.local.json asks the topic question on every message.

Then (the maintainer, 2026-11-03): a new topic while one is open waits in a topic file with its pictures and goes once
settled, and the resume after /settle checks the waiting topics. So it waits in `dev/topics/<name>.md` (State: waiting, words word for word,
pictures in dev/topics/images/); /settle comes only once the open topic settles, and its hand-over points at every
waiting file. The steps are in dev/skills/settle/SKILL.md. The hook listing open topics by itself is the tools item
topic-files.

Since 2026-11-03 11:35, a waiting topic no longer sits idle. A background Sonnet agent starts on it at once. It
writes the facts, cause, queued items, options, pick and questions in a "## Dig" section of the topic's own file. The
maintainer chose this over two or all topics debated side by side, since their answers are the bottleneck. Their
questions still come one topic at a time. DECISIONS "Chats settle by topic" has it, and the settle skill has the steps.

Since 2026-11-03 17:15 git ignores dev/topics/ as a whole, notes and pictures (dev/.gitignore). The maintainer's quiz
pick was to keep them out of git. They hold work names and screenshots, and the commit check refuses those names.
Decisions and items carry what lasts.

A topic that waits only on agents counts as settled. Save and clear at once, carrying the new message, and never work
the new topic in the old chat. The agents' reports land in their topic files. Why: on 2026-11-03 ready-to-merge-rows
was settled at 16:21, but I waited for agents and worked the review queue and eight more topics in that chat. The 15
MB limit came at 17:48. The maintainer: "should've settled more often".

On 2026-11-03 at 18:43 the maintainer reminded me to settle as the chat grows, too. A minute later they asked for size
to get its own command, since /settle has its own job. So a big chat gets /handover, queued as a tools item that day.
It saves the open topic and the hand-over, clears, and goes on with the same topic. /settle runs it after its own
checks. Until it ships, I hand over past about 5 MB, once the open topic waits only on agents. I save that topic with
`settle save` and "done" set to false. The 15 MB hook stays the backstop until then.

Since 2026-11-05 I never ask the maintainer to type /settle. The settle mod clears the chat and sends resume by
itself. So once a topic settles, or the size hook fires while the open topic waits only on agents, I run the settle
skill myself. **Why:** that evening I twice ended a reply with "Time to /settle". The maintainer asked if I had no
hooks yet, then told me to change whatever made me ask. The size hook in dev/hooks/sessionsize.ts says the same now.

Settle after every settled topic, at once. On the night of 2026-11-07 to 11-08 this chat settled about fifteen topics
without one /settle. The week split then found the dev chat's own replies cost 22.6 % of the week, mostly
context reread. The maintainer, 2026-11-08 01:32: "settle should happen after every settled topic". No size cap is wanted.

On 2026-11-08 at 20:46 the sweep of old topics deleted fixing-not-freed. Its state read "settled (follow-up ...)", and the sweep matched "settled" first. A state that holds "follow-up" stays, whatever word comes first.
