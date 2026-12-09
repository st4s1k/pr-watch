---
name: settle-reminder
description: "Clear by topic, not chat size; run /settle myself at once when a topic settles; a new topic waits in ~/.pr-watch-dev/topics/; hand-over points at waiting ones; topic states; away/night settle; ask to address open topics"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 3dc01813-f91f-4032-8807-2e8083b3e8c4
  modified: 2026-11-14T01:30:40.905Z
---

Clear by topic, not size. Topic settled = decision in DECISIONS.md + item queued + maintainer's last reply raises nothing more → I run the settle skill myself at once (2026-11-01; 2026-11-08 "settle after every settled topic"). 15 MB size hook = backstop only.
Why: 2026-11-08 ~15 topics settled in 1 chat w/o /settle; dev chat's replies cost 22.6 % of the week in context reread. 2026-11-03 waited for agents on a settled topic, hit 15 MB.
How:
- Never ask the maintainer to type /settle; settle mod clears + sends resume itself (2026-11-05 "Time to /settle" x2). Never ask whether to settle or how to pick (topics-tree-1): run /settle at once, decide what findings settle ([[initiative]]).
- Discern a new topic myself, also w/o the word "topic"; a hook asks the topic question on every message (2026-11-02).
- New topic while one is open → waits in `~/.pr-watch-dev/topics/<name>.md` (state waiting, their words word for word, pictures in ~/.pr-watch-dev/topics/images); background dig starts at once (2026-11-03). Steps: dev/skills/settle/SKILL.md + DECISIONS "Chats settle by topic, not by size". Dir is git-ignored (work names, screenshots).
- Topic waiting only on agents = settled: save + clear at once, carrying the new message; never work the new topic in the old chat. Same moment a decision is written + its queue agent started: /settle in that reply, new message rides as `carried` (2026-11-13 02:45-03:27 worked 6 topics in 1 chat, marked closed only when asked "when should settle happen?").
- Big chat → /handover (saves open topic, clears, continues same topic): as soon as topic waits only on agents + State lines hold everything, `settle save` w/ done false. No size bar: 2026-12-09 03:30 "clear the context often as soon as it is possible, without compromising information transfer, large sessions consume a lot of tokens".
- States: open, digging, waiting, settled, closed (2026-11-19 topics-1; old settled → closed, decided → settled). Settled = fix picked + item queued/built. Closed = /settle ran. /topics + devboard fold closed ones. A State line starts w/ one of these words ("all parts decided" made devboard count a state "all"); no background command writes a closed topic's file.
- Setting state closed by hand ≠ closing: each settled topic gets the settle skill at once, it closes it (2026-11-13 7 topics set closed by hand in 1 chat, no hand-over, no clear; again 2026-11-19). Settle sweep keeps a topic whose state holds "follow-up", whatever word first (2026-11-08 fixing-not-freed). Closed topics move to `~/.pr-watch-dev/topics/done/` (17 stayed in topics/).
- Topic whose goal is met settles at once w/o asking (2026-11-23 "why do you need me to say it?"); leftovers go to their owner topic, never kept in the done topic (neon-builds kept egui item's).
- Topic put off ("later") leaves topics/ in the same reply → later/ item in its lane beside the item it waits on (2026-12-02 app-name stayed "waiting" after "app name and split later", next resume asked again).
- Held settle isn't open-ended: near chat size limit settle + clear even w/ no resume, tell maintainer to type after (see checks).
- Topic that says settled gets /settle at once, no nudge: settle mod asks again at each reply end until closed. 2026-12-08 deep-ux-sweep said settled 01:45-03:10, mod asked once, no chat settled it; 2026-11-19 topics-tree + jira-comment-bug stayed open until asked.
- Always check open topics (`/topics`, ~/.pr-watch-dev/topics/), ask the maintainer to address them, few stay open; they don't want 20+ open (too much decision making). While away: decide alone, see [[talking-to-the-maintainer]] Away (2026-11-13 03:00).
- Never a bare topic: each gets a dig first (facts, options w/ pros/cons, pick argued vs each other option, ≤ 3 questions; enough to decide from alone, 03:22), ask w/ pick as Recommended. A topic a runner writes (test red after 2 fixes, DECISIONS 2026-11-13 03:20) gets its dig as soon as seen (03:21).
- Night, maintainer asleep: settle each topic as it closes; hand over as soon as state is saved, even w/ no topic open (stops chat growing all night, wasting usage; 2026-11-14 03:30 "don't forget to settle, handover and clear sometimes"). With Normal/Away modes (tools item one-away-mode, DECISIONS 2026-11-14) dev chat sets Away itself when the maintainer goes to bed, Normal when back (2026-11-14 04:06 "don't forget to set away mode").
- "Enough topics for the day" = topics they raise: stop offering new, close the one in hand; runner-written topics still get digs (2026-11-17 01:27). Why: queues already full, "we can keep doing it forever and never clear the queues" (01:26).
- Resume turn ≠ away: when the maintainer writes, open topics move (2026-11-19 answered "nothing to do" to a flow-watch note while 8 topics waited).
