---
name: plugin-architecture
description: PR Watch is a plugin architecture (core, hook points, features as plugins, test kit); foundation shipped v1.90.0; per-feature move-outs queued 2026-10-06; long-run language plan
metadata:
  type: project
---

The maintainer's goal (2026-10-06): faster development, no coupling, features built and tested alone and in
parallel, shorter tests, readable code "with a beautifully simple and clear topology", modelled on how the dev board
plugs into Claude Code. Call it the plugin architecture, never "lego" ("a more proffessional one?", "yes"). Spec:
dev/specs/plugin-architecture.md.

State: the foundation shipped in v1.90.0 ("Lego foundation", the name kept in the changelog). Queued 2026-10-06:
Channels retire (building), then "settle each finding together", the docs rename, and the move-outs at the queue's end
(health, my PRs, rebase, cards, settings, updates, reviews, watcher, server routes, dashboard pages), never channels.
Each move-out types its contract (pyright in the tests; the first sets it up); the dashboard's JS gets JSDoc checked
by tsc 7 in the tests (no build step ships).

Long run (the maintainer: "yes to all"): PR Watch stays Python (ships with nothing to install); the dev board and
its readers in TypeScript, /progress a board command with no Claude turn; the runner from bash to TypeScript, last.

**How to apply:** new specs build features as plugins; dev-side work follows the long-run order. Related:
[[clean-code-owner]], [[queue-order]], [[board-depends-one-way]].
