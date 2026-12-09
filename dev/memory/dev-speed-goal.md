---
name: dev-speed-goal
description: "The maintainer's goal since 2026-12-08: development 100 times faster. The cloud check is step one, and the next steps wait for its numbers"
metadata:
  node_type: memory
  type: project
  originSessionId: 641e1828-1010-4ecf-a337-9b4ea55dfa54
  modified: 2026-12-09T00:28:04.062Z
---

On 2026-12-08 at 18:59 the maintainer made development speed the goal. They want it 100 times faster, and said "move towards it".

The dig of that evening found two limits.
- The Mac's two cargo slots. An item waited 67 minutes for a slot and then held it for 41. More workers only made the line longer, and the pushes stayed near 40 a day.
- The Claude week. A built item costs about 0.22 % of the week, so a week holds about 450 items. 100 times more items would need 100 times the week.

So the dev chat reads the goal as less waiting and less usage per item.

Step one was queued high in Tools on 2026-12-08. A cloud build of App bugs and Refactor runs the item's full check. The Mac runs only the replay's short check (DECISIONS "At most two cargo builds at once on this Mac", the Then of 23:08).

On 2026-12-09 at 02:20 the maintainer asked for the progress, and the dev chat measured it.
- Pushes to main were 23 on 12-02, 41 on 12-06, 54 on 12-07 and 53 on 12-08. The goal has not moved them yet.
- The week was on its line, 68.4 % used at 68.4 % of the week. So step one cuts the wait, but the week holds no more items.
- From 12-08 00:00 to 12-09 02:15 the runners' sessions spent about 122 M units. Builds took 51 %, plans 26 %, reviews 18 % and the rest 5 %. A Fable plan took 2.33 M units on average, an Opus build 1.62 M and a Sonnet build 0.43 M.
- With each Opus and Fable session on Sonnet, an item costs about 1.6 times less. So 100 times needs more than a model change.
- Step one parked at 01:14, because the devboard does not build on Linux. It came back as one L item with the Linux work in it.

**Why:** the slots set the pace, and the cloud check makes them go about 15 times further. It went high in Tools because it speeds up the bugs and features lanes too.

**How to apply:** when step one ships, measure the cloud check's time and tokens. Then weigh the next steps with new numbers. One check for a batch of items fits once the red rate stays under 5 %. No plan for S and M items fits only if bug items, which have no plan, are not red more often than app items. Step two is the cost of an item. Weigh which stages an item can skip and which model each stage needs, from the step trace. See [[usage]] and [[machine-and-tools]].
