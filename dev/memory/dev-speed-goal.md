---
name: dev-speed-goal
description: "The maintainer's goal since 2026-12-08: development 100 times faster. The cloud check is step one, and the next steps wait for its numbers"
metadata:
  type: project
---

On 2026-12-08 at 18:59 the maintainer made development speed the goal. They want it 100 times faster, and said "move towards it".

The dig of that evening found two limits.
- The Mac's two cargo slots. An item waited 67 minutes for a slot and then held it for 41. More workers only made the line longer, and the pushes stayed near 40 a day.
- The Claude week. A built item costs about 0.22 % of the week, so a week holds about 450 items. 100 times more items would need 100 times the week.

So the dev chat reads the goal as less waiting and less usage per item.

Step one was queued high in Tools on 2026-12-08. A cloud build of App bugs and Refactor runs the item's full check. The Mac runs only the replay's short check (DECISIONS "At most two cargo builds at once on this Mac", the Then of 23:08).

**Why:** the slots set the pace, and the cloud check makes them go about 15 times further. It went high in Tools because it speeds up the bugs and features lanes too.

**How to apply:** when step one ships, measure the cloud check's time and tokens. Then weigh the next steps with new numbers. One check for a batch of items fits once the red rate stays under 5 %. No plan for S and M items fits only if bug items, which have no plan, are not red more often than app items. See [[usage]] and [[machine-and-tools]].
