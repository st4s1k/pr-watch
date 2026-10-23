---
name: settle-before-queue
description: "every UI change gets a rendered preview before it is queued, no exceptions; behaviour with nothing visible gets three lines; queue only after the maintainer's yes"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 91641b9c-ea39-475f-9f89-425e92ea9259
  modified: 2026-10-05T23:51:58.988Z
---

Before an item that changes what the maintainer sees or what runs by itself goes into the queue or inbox, show it:
a quick mockup (pictures/mock.py) for a look, or three short lines "what you'll see / what happens by itself / what
stays" for a behaviour, and queue it only after a yes. Never stop a running build for a wording change; queue a
follow-up instead unless the build would ship something the maintainer just ruled out.

**Why:** 2026-10-06, the maintainer agreed ("ok") after I listed the cost: four builds stopped or redone in one
evening (Connect three times, then "Fix" becoming a per-PR toggle), each 6–30 M units and 20–40 min, because items
were queued on my first reading of a request.

**How to apply:** the mockup or the three lines go in the reply that proposes the item; the inbox file is written in
the next turn, after the answer. Small behaviour fixes with no choice in them need no step; a UI change always does.

**UI changes: always a picture (2026-10-23):** "when I ask for UI changes I ALWAYS want to preview the changes before
queueing them". Three lines in words are not enough for anything that changes the look, however small (a gap, a
mark's size): render the mockup, look at it, show it, queue on the yes. See
[[preview-before-visual-builds]], [[usage-conservative]].
