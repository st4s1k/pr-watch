---
name: settle-reminder
description: "Clear by topic, not chat size; run /settle myself at once when a topic settles; a new topic waits in ~/.pr-watch-dev/topics/; hand-over points at open ones; topic states; settle in away mode; ask to address open topics"
metadata:
  node_type: memory
  type: feedback
---

Clear by topic, not size. Topic settled = decision in DECISIONS.md + item queued + maintainer's last reply raises nothing more → I run the settle skill myself at once, after every settled topic (2026-11-01, 11-08). Size hook = backstop only (5 MB of file until tools item size-reminder-counts-tokens lands, then tokens from 250k).
Why: 2026-11-08 ~15 topics settled in 1 chat w/o /settle; dev chat's replies cost 22.6 % of the week in context reread. 2026-11-03 waited for agents on a settled topic, hit 15 MB.
How:
- Never let Claude Code compact this chat; hand over + clear before that (2026-12-22: it compacted at 371k tokens while the file held 4.2 MB, so the MB hook stayed silent). Check the size regularly: `python3 -I ~/.pr-watch-dev/cloud/chat-size.py` each round; hand over at 250k, 300k at the latest. Max effort + long tool output = 120k tokens in 12 min: keep outputs short.
- Hand-over = temp file: only what is open, what waits + for whom, next step. No landed work, no old plans, no copy of a fact that has a place (git; cloud/branches.tsv, verdicts/, holds/, README.md; chat logs 30 days). State line ≤ 200 characters, State block ≤ 6,000 (2026-12-22: 25 KB file + 21 KB of State lines, mostly history).
- Never ask the maintainer to type /settle; settle mod clears + sends resume itself (2026-11-05 asked x2). Never ask whether to settle or how to pick (topics-tree-1): run /settle at once, decide what findings settle ([[initiative]]).
- Discern a new topic myself, also w/o the word "topic"; a hook asks the topic question on every message (2026-11-02).
- New topic while one is open → its own `~/.pr-watch-dev/topics/<name>.md` (`State: open`, their message word for word, pictures in ~/.pr-watch-dev/topics/images); background dig starts at once (2026-11-03). Steps: dev/skills/settle/SKILL.md + DECISIONS "Chats settle by topic, not by size". Dir is git-ignored (work names, screenshots).
- Topic waiting only on agents = settled: save + clear at once, carrying the new message; never work the new topic in the old chat. Same moment a decision is written + its queue agent started: /settle in that reply, new message rides as `carried` (2026-11-13 worked 6 topics in 1 chat, marked closed only when asked when a settle should happen).
- Big chat → /handover (saves open topic, clears, continues same topic): as soon as topic waits only on agents + State lines hold everything, `settle save` w/ done false. No size bar: clear as often + as soon as it loses no information, a large session costs many tokens (2026-12-09).
- States (DECISIONS "Topics use two fixed buckets, `Needs you` and `Open`…", 2026-12-12; replaced open/digging/waiting/settled/closed of 2026-11-19): `State: asking` = waits for the maintainer's pick or answer, `State: open` = anything else. A State line starts w/ one of these 2 words, any other shows in Build errors ("all parts decided" once made a state "all"); no background command writes a finished topic's file.
- Settled = fix picked + item queued/built; then /settle runs + `settle save` deletes the topic file. Never mark or delete a topic by hand instead: each settled topic gets the settle skill at once (2026-11-13 7 topics set closed by hand in 1 chat, no hand-over, no clear; again 2026-11-19). A topic w/ a follow-up still to do stays open (2026-11-08 fixing-not-freed).
- Topic whose goal is met settles at once w/o asking (2026-11-23); leftovers go to their owner topic, never kept in the done topic (neon-builds kept egui item's).
- Topic put off for later leaves topics/ in the same reply → later/ item in its lane beside the item it waits on (2026-12-02 app-name stayed in topics/ after its split was put off, next resume asked again).
- Held settle isn't open-ended: near chat size limit settle + clear even w/ no resume, tell maintainer to type after (see checks).
- Topic that says settled gets /settle at once, no nudge: settle mod asks again at each reply end until closed. 2026-12-08 deep-ux-sweep said settled for 85 min, mod asked once, no chat settled it; 2026-11-19 topics-tree + jira-comment-bug stayed open until asked.
- Always check open topics (`/topics`, ~/.pr-watch-dev/topics/), ask the maintainer to address them, keep few open: 20+ open = too many decisions at once (2026-11-13). Away: decide alone, see [[talking-to-the-maintainer]] Away.
- Never a bare topic: each gets a dig first (facts, options w/ pros/cons, pick argued vs each other option, ≤ 3 questions; enough to decide from alone, 2026-11-13), ask w/ pick as Recommended. A topic a runner writes (test red after 2 fixes, DECISIONS 2026-11-13) gets its dig as soon as seen.
- Away: settle each topic as it closes; hand over as soon as state is saved, even w/ no topic open (else the chat grows + wastes usage; 2026-11-14). Dev chat sets Away itself when the maintainer signs off, Normal when back (tools item one-away-mode, DECISIONS "One away mode for the dev chat, and no quiz while away", 2026-11-14).
- Maintainer says enough topics for the day = topics they raise: stop offering new, close the one in hand; runner-written topics still get digs. Why: queues are full already, more topics = never cleared (2026-11-17).
- Resume turn ≠ away: when the maintainer writes, open topics move (2026-11-19 answered "nothing to do" to a flow-watch note while 8 topics waited).
