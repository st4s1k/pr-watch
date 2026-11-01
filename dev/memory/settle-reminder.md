---
name: settle-reminder
description: "clear by topic, not chat size; when a topic settles (decision in DECISIONS.md, item queued, no follow-up), save the hand-over, then remind the maintainer in one line"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 6ac49edd-8dd8-4ab0-a3d7-67c8c4c3ca37
  modified: 2026-11-01T01:33:00.879Z
---

Clear by topic, not by chat size. A topic is settled when its decision is in DECISIONS.md, its item is queued, and the
maintainer's last reply raises nothing more on it. Then write the hand-over first (resume-here.md today; the topic's
own file once [[topics-and-settle]] ships), and end the reply with one line: "Settled: <topic>. Time to /clear."

**Why:** the maintainer, 2026-11-01: "we don't need to clear based on chat size, but based on topic lifecycle, then
persist the decisions before clear, and you could memorize to remind me to clear once a decision has been made and an
item has been queued". Not at the queue itself: that night, after By size was queued, they still asked "what about the
build row numbers?".

**How to apply:** the 15 MB size reminder stays as a backstop. Once /settle exists, name /settle instead of /clear.
Related: [[talking-to-the-maintainer]], [[queuing]].
