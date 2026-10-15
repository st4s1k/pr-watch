---
name: plugin-architecture
description: "PR Watch is a plugin architecture (core, hook points, features as plugins, test kit); foundation shipped v1.90.0; per-feature move-outs queued 2026-10-06; long-run language plan"
metadata:
  node_type: memory
  type: project
  originSessionId: 9de3aa59-02db-4d3e-95a1-503cd740a3ae
  modified: 2026-10-13T19:49:10.873Z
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

2026-10-13 the maintainer: "finish with the plugin architecture, the moveouts, and then features will continue to be
shipped as plugins" ("A LOT of .py in bin without packages"): move-outs now go first (groom.py rule flipped, tools
f96211d; DECISIONS "Move-outs come first"), their builders run the tests of the code they move, and the first item is
"Move-out: the map" (each loose bin/ and dashboard/ file named core or its plugin; it puts the still-needed parked
move-outs back). Rust/WASM asked the same day: parked in WORK.md Later, not for speed; reopens "stays Python" only on
the maintainer's word. Its stack, agreed ("y"): Rust core, Tauri, the page in Preact TSX built by Vite, checked by tsgo.
Tests (2026-10-13, "we can't put a limit on e2e tests, ask uncle bob if 99% coverage is enough"): never a cap or a
share target for any kind of test, never fewer checks; move-outs move a check of plain logic down a level (Humble
Object: a thin screen), screen checks stay end-to-end; coverage aims at 100%.

Add-ons (2026-10-15, "yes"): a plugin may offer its own hook points; an add-on is a flat plugin with `NEEDS`, off
with what it needs, two levels at most; reviews splits into reviews + reviewlock + reviewcard, sessions its own plugin
(spec section "Add-ons", queued after "Move-out: reviews, the rest").

**How to apply:** new specs build features as plugins; dev-side work follows the long-run order. Related:
[[clean-code-owner]], [[queue-order]], [[board-depends-one-way]].
