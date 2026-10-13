---
name: autorebase-tell-on-ship
description: "When the queue item 'My PRs rebase themselves when main moves' ships, tell the maintainer (asked from the jobs session)"
metadata:
  type: project
---

The jobs session asked for auto-rebase of the maintainer's PRs in channel `auto-rebase` (2026-10-01 22:07),
closed at 22:38 with: "tell the maintainer in your own session when it ships, not here". Queued as an L feature,
spec dev/specs/autorebase.md (switches global/panel/per repo, Rebase now per PR and Rebase all).

**Why:** the channel file is deleted; this session is the only place left to report the release.

**How to apply:** when queue.log shows it released, say so with its version in the next reply. Related:
[[panel-design-accepted]].
