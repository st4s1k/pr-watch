---
name: observer-during-live-use
description: "while the maintainer works PRs through channels, this session only watches and queues pr-watch fixes; it never acts in the channels"
metadata:
  node_type: memory
  type: feedback
  originSessionId: f34055ef-b61c-4b69-9799-b06d1ef9825a
  modified: 2026-10-03T15:02:51.465Z
---

While the maintainer fixes PR findings through channels (their Claude sessions in IntelliJ on jobs, web…), this pr-watch session is an observer and analyst only: watch the channels, the cards and actions.log, find friction and UX gaps, and turn them into queue items. Do not post in channels, close channels, mark findings or press dashboard actions for them; the IntelliJ sessions fix the issues.

**Why:** the maintainer (2026-10-03): "you are here only as an observer and analyzer to improve the process, make it less friction, better ux, just connect UI issues to the intellij claude session and let them fix the issues" — after this session had posted a note into web-149 and closed two channels through the dashboard API.

Confirmed the same day: "good to see you catching and fixing bugs on your own" (after spotting from actions.log that 8 full reviews came from description edits alone, and a crash in usage.py that would have stalled the runner). Keep watching the logs unasked and queue what wastes tokens or time, with the numbers.

**How to apply:** joining a channel means a participant line marked "listening", then a Monitor; report what was seen and what was queued. A step that would act (a message, a Close, a mark) is suggested to the maintainer instead. See [[autonomous-queue-work]].

"Why is this PR not X?" with a card's screenshot asks whether pr-watch has a bug: answer that, queue it if yes, and leave the PR's own fix (a rebase, a push) to the session that works on it; do not carry it into the notes as an open item. The maintainer (2026-10-05, on web #150 left in conflict): "don't worry about other session's work, I just wanted to know if it is a bug".
