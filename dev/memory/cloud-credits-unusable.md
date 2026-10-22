---
name: cloud-credits-unusable
description: "$250 cloud credit (expires 2026-11-05): $7 left on 2026-10-17 ~12:30; 2 S items cost ~$5; queue-next2 spends the rest; ask the balance before a cloud build; at $0 cloud bills the plan"
metadata:
  node_type: memory
  type: project
  originSessionId: c6024343-ee43-42f3-9ae7-c125a8d5a174
  modified: 2026-10-09T23:46:16.340Z
---

On 2026-10-10 the maintainer asked about a $250 "Cloud session credit" (claude.ai settings, expires 2026-11-05; it
pays only for cloud sessions; "Usage credits" past the plan limit are a separate $0 balance). A trial cloud build was
dropped before any upload. The maintainer: "drop trial".

**Why:** pr-watch and the team repos are on github.example.com (GitHub Enterprise). Cloud sessions reach GHES only on
Team/Enterprise plans; the account is a personal one. A session started from an upload (a depth-1 copy is 29 MB, the
full repo 812 MB, the limit 100 MB) cannot push back, and the docs list no download or patch export. Self-hosted
environments are Team/Enterprise only and bill plan usage. The one way left, a private github.com copy, was offered
and not taken.

**How to apply:** don't propose cloud builds again unless the plan or the git host changes; if asked, say these three
blockers.

2026-10-15: the git host changed for pr-watch itself: the private github.com copy (st4s1k/pr-watch, [[personal-github-copy]]) now exists, so a cloud session can clone it and push a branch there. Team repos (GHES) still can't. The maintainer asked again ("can we use it for the queues?"); offered: cloud builds push a branch to the copy, the local runner checks, merges and releases.

2026-10-17: cloud builds ran since 2026-10-15 (cloud-item.sh, [[cloud-group]]). Credit left: $77 of $250 (~$173 in
about two days, ~$15 a build). At $0 cloud sessions bill the plan's usage. **How to apply now:** spend the rest on
M/L items only, ~5 builds; stop starting cloud builds before it runs out, unless the maintainer says otherwise.

2026-10-17 evening: the maintainer: "prioritize and use all my credits and weekly usage". 6 more cloud sessions (5 builds
of grouped bugs + 1 rebase) landed 31 bugs (v1.175.0, v1.175.1); credit likely near $0. Grouping several S bugs per
cloud build worked: one session, one commit per item. Ask the maintainer for the balance before the next cloud build.

2026-10-17 (later): the maintainer's screenshot: $14 of $250 left. That is about one grouped-bugs build (~$12-15).
2026-10-17 later: $12 left after bugs-last4 (it found the bugs already fixed on main).
2026-10-17 ~12:30: $7 left after queue-top2 (2 S items, ~$5). Started queue-next2 (Queue 1-2, both S) with the $7.
2026-10-17 ~13:30: $4 left after queue-next2 (2 S, ~$3). Started queue-next1 (1 S) with it.
2026-10-17 ~14:00: $2 left after queue-next1 (1 S, ~$2). No more cloud builds: the rest would bill the plan.
2026-10-17 ~14:30: the credit line is gone from settings: all $250 used. Cloud sessions now bill the plan's usage.
2026-10-17: the credit was a one-time promotion (no monthly renewal). The maintainer: not paying for extra usage, but keep the cloud code ("maybe someone will be willing to spend cloud credits, we would have controls for that in devboard"). All runners' cloud switches set off (tools was on). **How to apply:** no cloud builds, every switch off, unless the maintainer turns one on.

Recorded in DECISIONS.md (2026-10-22).
