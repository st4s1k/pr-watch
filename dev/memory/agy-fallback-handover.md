---
name: agy-fallback-handover
description: "Claude week out → agy goes on by itself (watchdog in away, dock chat at its next msg); handover-agy.md = rules + where the state is; the topics' State lines = the hand-over"
metadata:
  type: feedback
---

2026-12-04 maintainer: "forget the gate, I still have agy just in case", then "just have some instructions prepared before week usage ends and a simple way to handover it to agy". usage gate → `whole` that evening (builds never wait for the Claude week).
2026-12-09 03:29 maintainer: "make sure a transition to antigravity is seamless when your usage for the week is used up".

**Why:** agy (Google AI Ultra 20x) = the fallback → holding builds to save the Claude week buys nothing ([[claude-plan-ends]]).

**How to apply:**
- takeover is automatic: away mode → watchdog starts `pr-watch-dev-handover` on agy when Claude week ≥ 100 % + agy has room (`dev/board-window/src/watchdog/handover.rs`). dock chat (devboard/app) switches CLI at its next msg, first words point at the hand-over (`devchat.rs` first_words_for). terminal dev chat in normal mode: the maintainer moves to the dock chat.
- the hand-over = open topics' `State:` + `## State` lines → keep them current after every step (seamless needs no catch-up). `~/.pr-watch-dev/topics/handover-agy.md` holds only rules + where the state is, no company data (its step list went stale a day, 2026-12-09); its `## Start` command is what the watchdog runs: `cd ~/Workspace/pr-watch && agy -i "Read ~/.pr-watch-dev/topics/handover-agy.md, then continue the open topics."`.
- root `AGENTS.md` item 8 points agy at it; it also loads `dev/memory/MEMORY.md` → agy follows the same notes.
- deeper guide: `dev/specs/agy-compat.md` §6.
- leave the gate as the maintainer set it ([[usage]]).
