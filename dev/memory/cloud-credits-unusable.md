---
name: cloud-credits-unusable
description: "The $250 cloud session credit (expires 2026-11-05) can't serve pr-watch builds; trial dropped 2026-10-10"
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
