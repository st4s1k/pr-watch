---
name: settle-reminder
description: "Clear by topic, not chat size; run /settle myself at once when a topic settles; a new topic waits in ~/.pr-watch-dev/topics/; the hand-over points at the waiting ones"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 3dc01813-f91f-4032-8807-2e8083b3e8c4
  modified: 2026-11-14T01:30:40.905Z
---

Clear by topic, not by size. A topic is settled when its decision is in DECISIONS.md, its item is queued and the maintainer's last reply raises nothing more. Then I run the settle skill myself, at once (2026-11-01, 2026-11-08 "settle after every settled topic"). The 15 MB size hook is only a backstop.

**Why:** 2026-11-08 about fifteen topics settled in one chat with no /settle, and the dev chat's replies cost 22.6 % of the week in context reread. 2026-11-03 I waited for agents on a settled topic and hit 15 MB.

**How:**
- Never ask the maintainer to type /settle. The settle mod clears and sends resume itself (2026-11-05, "Time to /settle" twice).
- Discern a new topic myself, even without the word "topic". A hook asks the topic question on every message (2026-11-02).
- A new topic while one is open waits in `~/.pr-watch-dev/topics/<name>.md` (state waiting, their words word for word, pictures in ~/.pr-watch-dev/topics/images). A background dig starts on it at once (2026-11-03). Steps are in dev/skills/settle/SKILL.md and DECISIONS "Chats settle by topic, not by size". ~/.pr-watch-dev/topics is git-ignored (work names, screenshots).
- A topic that waits only on agents counts as settled. Save and clear at once, carrying the new message. Never work the new topic in the old chat.
- A big chat gets /handover (saves the open topic, clears, continues the same topic). Hand over as soon as the topic waits only on agents and its State lines hold everything, with `settle save` and done false. No size bar: the maintainer on 2026-12-09 03:30, "clear the context often as soon as it is possible, without compromising information transfer, large sessions consume a lot of tokens".
- A topic's states are open, digging, waiting, settled, closed (the maintainer, 2026-11-19, topics-1, renamed decided to settled and the old settled to closed). Settled means the fix is picked and the item queued or built. Closed means /settle ran. /topics and the devboard fold the closed ones.
- Changing a topic's state line to closed by hand is not closing it. Each settled topic gets the settle skill at once, and the skill closes it. On 2026-11-13 seven topics were set closed (then called settled) by hand in one chat, with no hand-over and no clear.
- The settle sweep keeps a topic whose state holds "follow-up", whatever word comes first (2026-11-08 fixing-not-freed).
- Always check the open topics (`/topics`, ~/.pr-watch-dev/topics/) and ask the maintainer to address them, so few stay open. They do not want 20+ open: too much decision making. While they are away, decide alone with the Recommended pick and write the reasons in the topic and DECISIONS (2026-11-13 03:00).
- Never bring a bare topic: each one gets a dig first (facts, options each with pros and cons, a pick argued and defended against each other option, at most three questions; enough to decide from alone, 03:22), and I ask with the pick as Recommended. A topic a runner writes (a test red after two fixes, DECISIONS 2026-11-13 03:20) gets its dig as soon as I see it (2026-11-13 03:21).
- At night, while the maintainer sleeps, settle each topic as it closes, and hand over as soon as the state is saved, even with no topic open. That stops the chat growing all night and wasting usage (2026-11-14 03:30, "don't forget to settle, handover and clear sometimes").
- 2026-11-13 02:45-03:27: I worked six topics in one chat and marked them closed (then called settled) only when the maintainer asked "when should settle happen?". The moment a decision is written and its queue agent is started, run /settle in that same reply; a new message then rides along as `carried`, never worked here.
- Once the modes are Normal and Away (tools item one-away-mode, DECISIONS 2026-11-14), the dev chat sets Away itself when the maintainer goes to bed, and Normal when they are back (2026-11-14 04:06, "don't forget to set away mode").
- When the maintainer says "enough topics for the day", they mean topics they raise. Stop offering new ones and close the one in hand. Topics a runner writes (a test red after two fixes) still get their dig (2026-11-17 01:27). Why: the queues were already full, and "we can keep doing it forever and never clear the queues" (2026-11-17 01:26).

- A resume turn is not "away". When the maintainer writes, open topics move. On 2026-11-19 I answered "nothing to do"
  to a flow-watch note while 8 topics waited.

- A topic whose goal is met settles at once, without asking (2026-11-23, "why do you need me to say it?"). Leftovers go to their owner, never kept in the done topic.

- A topic the maintainer puts off ("later") leaves topics/ in the same reply. It becomes a later/ item in its lane, beside the item it waits on. On 2026-12-02 app-name stayed "waiting" after "app name and split later", and the next resume asked about it again.
