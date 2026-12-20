---
name: a-vip-item-with-parts-left-goes-before-a-plain
date: 2026-11-23
section: how-we-build
state: in force
---

# A VIP item with parts left goes before a plain item (2026-11-23).

A free builder takes the next part of a VIP item that has parts left before it takes a plain item. While that item's last
part is in its check, the builder waits for its push and then builds the next part. It starts no plain item in between. The
rule is a requirement of the tools bug "An item with parts left keeps its lane until its last part ships", with its own
test. It holds once that bug ships.

Why: on 2026-11-23 the Claim item and the egui item both had parts left. Builder 1 took Claim while egui part 26 was in
its check, so the VIP item waited behind a plain one. On 2026-11-23, the maintainer ruled that once the parts-left bug ships, a VIP item with parts left wins the builder over a plain item.

Then (2026-11-23, later). The builder does not wait for the last part's push. It builds the next part on the part in its
checks, as "Part N+1 of an item starts from part N's checked commit while part N is still in its checks" says.

Then (2026-12-01). A high item with parts left keeps this rule. See "A queue item has a priority: low, medium, high or urgent; it replaces VIP".
