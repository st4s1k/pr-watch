---
name: vip-is-the-one-mark-that-puts-an-item-first
date: 2026-11-21
section: how-we-build
state: in force
---

# VIP is the one mark that puts a queue item first (2026-11-21).

A queue item had two ways to go first, `pinned` and VIP. Pins are gone. VIP is the only mark. What pinned an item now
marks it VIP through the same code as `prw-dev run vip <lane> "<title start>"`: the groom, the watchdog's tend for the head
of a stuck lane's chain, and `queuedir retry`. The item field `pinned`, `queuedir pin` and the groom's `move ... pinned` are
deleted, and so is the pinned-first run in the order (the S docs jump, the 72 h jump and the turns stay). An old
`"pinned": true` in an item file is read and ignored, and a rewrite of the file drops it.

Why: the board never drew a pin, so a pinned item sat at #2 or #3 with nothing saying why. VIP has a violet bar, a pill and
a right-click menu to take it off. On 2026-11-21, the maintainer noted that having both Pin and VIP is confusing, and chose deleting Pin.

Then (2026-12-01). Priority replaces VIP once its item ships: a VIP item becomes high. See "A queue item has a priority: low, medium, high or urgent; it replaces VIP".
