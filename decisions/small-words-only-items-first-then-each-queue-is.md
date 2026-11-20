---
name: small-words-only-items-first-then-each-queue-is
date: 2026-10-06
section: how-we-build
state: in force
---

# Small words-only items first, then each queue is ordered by turns over size: S S S M M L, round and round; within a size, bug > behaviour > feature > docs > polish, then the oldest; the move-outs last in their size; an item queued over 72 hours ago goes right after the small words-only ones.

Then (2026-11-21, the maintainer: "having pin and vip is confusing"): no item is pinned, so nothing goes before the small words-only items but a VIP one (the VIP marks lift items over this order). Was: "right after the pinned ones", pinned first, then the S docs, then the 72 h.

Then (2026-11-03): an S item of kind docs (words only, a
skill's text included) goes right after the pinned and VIP ones (item small-docs-items-first). Was: it waited for
S's turn, last inside it. Why: the maintainer, 2026-11-03: "small change, no tests, should be quick, those kind of
items should be prioritized". A size with no item passes its turn to the next; XL takes L's turn. Each item carries
its size and kind after its title and a "Queued:" line. A new item goes in by the rule, not on top (runner/groom.py).
The turn of each list (queue, bugs, tools, testfix) is kept in state/queue-turns.json and moves on when
a runner starts an item. The maintainer's "not important" makes it polish. Bugs follow the same turns.
Why: the maintainer, 2026-10-21: "I want a weighted round robin on the queues, to avoid item starvation", then "yes,
build it". History: before, "ORDER (queue) BY size, importance", then "size asc, importance desc"; then
(2026-10-15) "behavior feature and polish first, ordered by size S first, then everything else", with the move-outs
at the bottom because "they eat too much usage, I want actual useful features".
Also (2026-10-22): no pins to the bottom of any queue. The maintainer: "I'd rather you not pin stuff to the bottom
of the queue (any queue) but just move it there, so that if it stays too long our priority algo saves it from
starvation". A low item (polish the maintainer wants last) carries "Placed: last". That is the bottom of the list,
where the 72 h jump still lifts it (shipped 2026-10-23; an old "Pinned: last" reads the same). Move-outs
go after every visible item (2026-10-06, "yes reorder the queue, move-outs last", for colleagues to
get the polished product fast).
