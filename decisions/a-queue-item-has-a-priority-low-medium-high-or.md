---
name: a-queue-item-has-a-priority-low-medium-high-or
date: 2026-12-01
section: how-we-build
state: in force
---

# A queue item has a priority: low, medium, high or urgent; it replaces VIP (2026-12-01).

Each queue item has one priority. A new item is medium. A VIP item becomes high, and the VIP mark goes. A lane builds its
highest priority first. Within one priority, the queue order decides, and the maintainer can drag an item in it. The
devboard shows a Priority column the maintainer can change.

Urgent is the maintainer's only. An urgent item builds next in its lane and never stops the build in flight. It passes the
gate and the daily limits, our own limits, but it stops at the week's real limit.

The groom sets the priority by kind. In the Tools lane, speed and cost of the dev process are high, and QoL is low. A bug
that breaks a lane is high, other bugs are medium. The groom never changes a priority the maintainer set.

Why: VIP and a planned Urgent flag were two marks for one question, what goes first. The maintainer (2026-12-01) asked for a
priority column with ordering inside each level, and the groom aware of it. Earlier the same night: an urgent item "builds
before vip and ignores usage software limiters", and performance and efficiency items go before QoL items in Tools,
"cause it's about how good is the quality of development process".

Then (2026-12-01, later). High no longer skips the usage gate, as VIP did. Only urgent passes it, so a lane full of high items still waits for the gate.

Then (2026-12-02). The dev chat may set urgent, on the maintainer's word: "I allow you to make items urgent if needed". It calls the command with `QUEUE_BY=dev-chat`; the file says `priority_by: dev-chat`. The groom, queue-add, the watchdog and other agents still may not set urgent, and the groom never changes a dev chat urgent, as with the maintainer's priority. The dev chat may raise a maintainer's priority to urgent, never lower it.

Then (2026-12-01, later). The maintainer can hand a level back to the groom. The level stays until the groom's next pass. The maintainer cannot hand urgent back.
