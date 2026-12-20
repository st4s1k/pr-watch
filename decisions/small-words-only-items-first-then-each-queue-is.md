---
name: small-words-only-items-first-then-each-queue-is
date: 2026-10-06
section: how-we-build
state: in force
---

# Small words-only items first, then each queue is ordered by turns over size: S S S M M L, round and round; within a size, bug > behaviour > feature > docs > polish, then the oldest; the move-outs last in their size; an item queued over 72 hours ago goes right after the small words-only ones.

Then (2026-11-21): the maintainer found both `pin` and `vip` confusing. No item is pinned, so nothing goes before the small words-only items but a VIP one (the VIP marks lift items over this order). Was: "right after the pinned ones", pinned first, then the S docs, then the 72 h.

Then (2026-11-03): an S item of kind docs (words only, a
skill's text included) goes right after the pinned and VIP ones (item small-docs-items-first). Was: it waited for
S's turn, last inside it. Why: on 2026-11-03, the maintainer prioritized small, test-free changes as quick wins. A size with no item passes its turn to the next; XL takes L's turn. Each item carries
its size and kind after its title and a "Queued:" line. A new item goes in by the rule, not on top (runner/groom.py).
The turn of each list (queue, bugs, tools, testfix) is kept in state/queue-turns.json and moves on when
a runner starts an item. Items the maintainer marks low priority become polish. Bugs follow the same turns.
Why: on 2026-10-21, the maintainer asked for weighted round-robin queues to prevent item starvation and approved building it. History: earlier queues sorted by size ascending and importance descending. On 2026-10-15, behavior, feature, and polish items sorted first by size S, with move-outs at the bottom to save usage for features.
Also (2026-10-22): no pins to the bottom of any queue. The maintainer asked to move items to the bottom instead of pinning them, so the priority algorithm saves them from starvation. A low item (polish the maintainer wants last) carries "Placed: last". That is the bottom of the list,
where the 72 h jump still lifts it (shipped 2026-10-23; an old "Pinned: last" reads the same). Move-outs
go after every visible item (2026-10-06, approved reordering with move-outs last to deliver polished product changes faster).
