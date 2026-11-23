---
name: part-n-1-of-an-item-starts-from-part-ns-checked
date: 2026-11-23
section: how-we-build
state: in force
---

# Part N+1 of an item starts from part N's checked commit while part N is still in its checks (2026-11-23).

When part N of an item is built, the builder goes on at once with part N+1 of the same item. It builds on part N's commit
while part N waits in its checks, and it takes no other item first. One build and one ship run at a time, as for two
items. Part N pushes first, then part N+1's checks start.

If part N's fix session changes its commit, part N+1 is replayed onto the fixed commit. If it does not replay, part N+1 is
built again on the fixed part N, and the item is not parked. If part N is parked, part N+1's commit is dropped and the item
is parked once.

Why: the maintainer (2026-11-23 14:55) said yes to "Part N+1 of an item starts from part N's checked commit while part N is
still in its checks". On 2026-11-23 egui part 26 was built at 13:34 and pushed at 13:48. The lane took another item at
13:36, and the next egui part started at 14:47. The builder sat idle or built something else while a part waited for its
checks.

Rejected: waiting for the push. That idles the builder for the length of the checks (14 minutes here) or lets another item
in between. Also rejected: parking part N+1 when it does not replay. A rebuild costs one session, and a park takes the whole
item out of its lane.

Then (2026-11-23). This replaces the wait in "A VIP item with parts left goes before a plain item". The builder does not
wait for the push. It builds the next part on the part in its checks.
