---
name: docs-follow-features
description: Every visible item updates its docs and pictures; a daily docs sweep (tools queue) queues fixes for drift between items
metadata:
  type: feedback
---

The maintainer, 2026-10-13: "and in docs, dont forget a docs sweep periodically to keep everything up to date, images
docs etc". Items that add something visible say where it goes in the docs (docs/using/…, README) and which pictures
change, made by the README-pictures tooling. The tools queue holds "Once a day a short docs sweep …" (queued
2026-10-13): it queues one S · docs item per drifted page; it changes nothing itself.

**Why:** builders fix only their own item's docs; pages, pictures and skill gists drift between items.

**How to apply:** when writing a queue item with a visible change, add its docs page and pictures to Expected; same
for the dev board (its README, preview.txt) and plugins. Related: [[tour-follows-features]], [[settle-before-queue]].

Recorded in DECISIONS.md (2026-10-22).
