---
name: pr-watch-has-a-plugin-architecture-a-small-core
date: 2026-10-06
section: how-we-build
state: in force
---

# PR Watch has a plugin architecture: a small core, its hook points, features as plugins; tests by feature

(docs/development/architecture.md). Three layers, calls go down only. Core (`bin/core/`) is the only part that touches the outside
world, one adapter each with a stand-in for tests (ports and adapters). It imports only core. A feature
(`bin/<name>/`: `api.py`, `README.md`, `tests/`) imports core, its own modules and other features' `api` only. It
plugs into the host's hook points with `register(host)` (check.start, check, pr.changed, card.parts, routes,
settings, errors). Turning it off is not registering it. The top (the watcher, the dashboard, the app shell) only
wires, and reaches a feature only through its `api`. `tests/test_layers.py` fails an import that goes
up, into a feature's insides, or round in a circle. A feature's tests run on the test kit (`tests/kit.py`,
the host with core's fakes) in seconds; `tests/run.sh --changed <path>…` runs the tests that cover a
change. prwatch.py keeps every moved name until its callers move, and wires the app's host (`HOST`,
`FEATURES`). The errors feature is the first plugin.
Why: the maintainer (2026-10-06): "my goal is to improve development speed, remove coupling, independent
components can be tested and developed independently and in parallel, like legos, and decrease testing time",
"and make the code readable, with a beautifully simple and clear topology", "you see that we don't have to
retest the whole terminal code to test the dashboard?"; "yes" to the foundation. The name: "is there a better
terminology than lego? a more professional one?", then "yes" to "plugin architecture" (the textbook name; the
shipped v1.90.0 "Lego foundation" keeps its name in the changelog).
Then (2026-10-13): Rust/WASM was asked and is parked, not for speed; "stays Python" reopens only on the maintainer's
word. If it comes, the stack is agreed ("y") as Rust core, Tauri, the page in Preact TSX built by Vite, checked by
tsgo. Tests (the maintainer: "we can't put a limit on e2e tests, ask uncle bob if 99% coverage is enough"). Never a
cap or a share target for any kind of test, never fewer checks. A move-out moves a check of plain logic down a level
(Humble Object: a thin screen). Screen checks stay end-to-end. Coverage aims at 100 %. Then (2026-10-15, "yes"):
add-ons: a plugin may offer its own hook points. An add-on is a flat plugin with `NEEDS`, off when what it needs is
off, two levels at most. The plugin reviews splits into reviews, reviewlock and reviewcard, and sessions becomes its
own plugin. Then (2026-10-29): the maintainer's word came. The backend moves to Rust, one piece at a time ("PR Watch
moves to Rust one piece at a time"). Windows and Linux too, the window in Tauri. The page in htmx, not Preact TSX.

Then (2026-12-06, topic provider-ports-shape). The core gets smaller. Its concrete GitHub, git, Jira, Claude, agy and
host code moves to one leaf crate, `prw-adapters`, and `prw-core` splits by how often its parts change. See "PR Watch
moves to a pure core one flow at a time, the ticket flow first, behind three ports shaped by its needs".
