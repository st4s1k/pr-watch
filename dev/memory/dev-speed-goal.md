---
name: dev-speed-goal
description: "Goal since 2026-12-08: development 100x faster. Cloud check = step 1; next steps wait for its numbers; step 2 cuts tokens per item, never a weaker model"
metadata:
  node_type: memory
  type: project
  originSessionId: 641e1828-1010-4ecf-a337-9b4ea55dfa54
  modified: 2026-12-09T01:09:23.705Z
---


2026-12-08 18:59 maintainer made dev speed the goal: 100x faster, "move towards it".

Dig of that evening found 2 limits:
- Mac's 2 cargo slots: item waited 67 min for a slot, held it 41; more workers = longer line; pushes stay ~40/day.
- Claude week: built item ≈ 0.22 % of week → ~450 items/week; 100x items needs 100x week.
→ goal = less waiting + less usage per item.

Step 1 queued high in Tools 2026-12-08: cloud build of App bugs + Refactor runs the item's full check; Mac runs only the replay's short check (DECISIONS "At most two cargo builds at once on this Mac", Then of 23:08). Parked 01:14 b/c devboard doesn't build on Linux; came back as 1 L item w/ the Linux work in it.

2026-12-09 02:20 progress measured:
- Pushes to main: 23 (12-02), 41 (12-06), 54 (12-07), 53 (12-08). Goal hasn't moved them yet.
- Week on its line: 68.4 % used at 68.4 % of week → step 1 cuts wait, week holds no more items.
- 12-08 00:00 → 12-09 02:15 runners' sessions ≈ 122 M units: builds 51 %, plans 26 %, reviews 18 %, rest 5 %. Fable plan avg 2.33 M units, Opus build 1.62 M, Sonnet build 0.43 M.
- I said Sonnet makes an item only 1.6x cheaper; 02:57 maintainer corrected twice: a weaker model is not the way. Tokens per item aren't fixed: cut what each session reads, writes, hands on.
- 2026-12-09 sessions: Opus plan 46 turns, context 30 k → 137 k (each turn rereads all); Sonnet build 23 turns, 41 k → 107 k. Each runner session starts w/ ~7 k tokens unused (skill list, dev chat's open topics). 03:05 start context via `claude -p`: no tools 2,783; 6 tools of a build 7,611; all built-in tools 20,789; runner sessions start at 30-41 k.
- 1 instruction in 6 forms (tokens): short code 70, terse English 96, Chinese 111, our STE English 115, JSON 120, Romanian 125, programmer shorthand 87, YAML/pseudocode 98, unified diff 125. Shorthand = best form needing no key (model knows it).
- Maintainer asked for own tokenizer (work needs no astrophysics). Claude's tokenizer is fixed, price per token, other knowledge costs nothing. Matching cut: a session loading only its job's tools + rules.
- This dev chat: 109 turns in 1 h, context 27 k → 230 k, reread 16.2 M tokens ≈ 2.5 M units → dev chat's own turns cost too.

Why: slots set the pace; cloud check makes them go ~15x further; high in Tools b/c it speeds bugs + features lanes too.
How: when step 1 ships, measure cloud check time + tokens, then weigh next steps w/ new numbers. 1 check for a batch fits once red rate < 5 %. No plan for S/M items fits only if bug items (no plan) aren't red more often than app items. Step 2 = cut tokens per item: fewer turns, smaller context, hand-offs sparing the next session a read. Never propose a weaker model. See [[usage]], [[machine-and-tools]].
