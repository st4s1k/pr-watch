---
name: cloud-credits-unusable
description: "$250 cloud credit (expires 2026-11-05): $14 left on 2026-10-17 (later) (~1 build); ask the balance before a cloud build; at $0 cloud bills the plan"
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
