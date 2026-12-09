---
name: dev-speed-goal
description: "The maintainer's goal since 2026-12-08: development 100 times faster. The cloud check is step one, and the next steps wait for its numbers"
metadata:
  node_type: memory
  type: project
  originSessionId: 641e1828-1010-4ecf-a337-9b4ea55dfa54
  modified: 2026-12-09T01:09:23.705Z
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
- The dev chat said a move to Sonnet makes an item only 1.6 times cheaper. At 02:57 the maintainer corrected it twice. A weaker model is not the way. The tokens of an item are not fixed, so cut what each session reads, writes and hands on. The dev chat had taken the tokens of an item as fixed.
- Two sessions of 2026-12-09 showed where the tokens go. An Opus plan took 46 turns, and its context grew from 30 k to 137 k tokens. Each turn reads the whole context again. A Sonnet build took 23 turns, from 41 k to 107 k. Each runner session also starts with about 7 k tokens it does not use, such as the skill list and the dev chat's open topics.
- At 03:05 the dev chat measured the start context with claude -p. No tools took 2,783 tokens, the six tools of a build 7,611, and all built-in tools 20,789. Runner sessions start at 30 k to 41 k.
- One instruction in six forms gave these token counts. A short code took 70 and terse English 96. Chinese took 111, our STE English 115, JSON 120 and Romanian 125. Programmer shorthand took 87, YAML and pseudocode 98, and a unified diff 125. Shorthand is the best form that needs no key, since the model knows it already.
- The maintainer asked for a tokenizer of our own, since the work needs no astrophysics. Claude's tokenizer is fixed, and the price is per token, so the model's other knowledge costs nothing. The cut that matches the idea is a session that loads only the tools and rules of its job.
- This dev chat used 109 turns in one hour, and its context grew from 27 k to 230 k tokens. It read 16.2 M tokens again, about 2.5 M units. So the dev chat's own turns are a cost too.
- Step one parked at 01:14, because the devboard does not build on Linux. It came back as one L item with the Linux work in it.

**Why:** the slots set the pace, and the cloud check makes them go about 15 times further. It went high in Tools because it speeds up the bugs and features lanes too.

**How to apply:** when step one ships, measure the cloud check's time and tokens. Then weigh the next steps with new numbers. One check for a batch of items fits once the red rate stays under 5 %. No plan for S and M items fits only if bug items, which have no plan, are not red more often than app items. Step two cuts the tokens of an item. It means fewer turns, a smaller context, and hand-offs that spare the next session a read. Never propose a weaker model for it. See [[usage]] and [[machine-and-tools]].
