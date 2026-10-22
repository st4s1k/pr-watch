---
name: check-queue-before-queuing
description: "before writing any queue item, search the queue, bugs and inbox for overlap; propose the general fix first; change applied items only by remove+add"
metadata:
  node_type: memory
  type: feedback
  originSessionId: af41a6b1-f797-44c0-b149-325e1eff46d9
  modified: 2026-10-19T10:55:23.487Z
---

On 2026-10-19 the maintainer had to ask "check the queue itself, maybe it is already queued or it can be integrated
in a queue item that touches the same code": the Decisions item duplicated queue item 10 ("Questions for others"),
and two fixes belonged in the Ready item. Then "merge Decisions into item 10". The same day "it's not about maven
even, should be a generalized fix" (I had proposed a Maven-only test queue).

**Why:** duplicates and narrow fixes cost the maintainer rounds and the runner rework; an inbox file edited after the
runner applied it is silently lost (the ticket-change and architecture items, 2026-10-19).

**How to apply:** before proposing or writing an item, grep WORK.md Queue/Bugs, dev/inbox and dev/inbox/bugs by its
words and the files it touches; fold into an item that changes the same code, say which. Propose the general class
of fix first, the example second. To change a queued item: remove-<name>.txt + run-queue.sh queue-add of the new text, never
edit an inbox file that may be applied. Related: [[grooming-means]], [[settle-before-queue]], [[queue-order]].

2026-10-22 again ("make sure it isn't covered by other items in the queue first, remember that"): I offered to queue
the stale "AC 9 partly · you" fix without checking. The overlap check comes before the offer: an offer to queue names
the item it folds into, or says none covers it.
