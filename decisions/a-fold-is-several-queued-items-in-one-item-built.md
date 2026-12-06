---
name: a-fold-is-several-queued-items-in-one-item-built
date: 2026-10-31
section: how-we-build
state: in force
---

# A fold is several queued items in one item, built one part per session (2026-10-31; parts since 2026-11-14).

Its
content lists each part's own text file, unchanged; its needs are the parts' needs; items that needed a part need
the fold. Its size stays L (the queue knows S, M, L). Only a single item's XL is split into parts.
Why: the maintainer, 2026-10-31: "not parallel, but in the same building session", "content is an array, you can
add multiple sources to a queue item", "allow xl".
Then (2026-11-14 12:33, commit 8f46791a5). A fold's build does the next unbuilt part only, one commit per part. Why:
the maintainer, 2026-11-14 12:05, "fold them and have them shipped in parts".
Then (2026-11-23 14:55). The next part builds on the built part while it is in its checks. The rule is "Part N+1 of an item
starts from part N's checked commit while part N is still in its checks".
Then (2026-12-01). One build session writes all the parts not yet built, one commit per part, and the item is checked
and reviewed once. A session cut off after some parts leaves the item queued, and the next build goes on at the first
unbuilt part. See "An item built in parts is built in one session and reviewed once, at the item's size".
Then (2026-12-01). A fold writes one merged `items/<id>.md` file with `Part <n>` marker lines and no `content` field.
