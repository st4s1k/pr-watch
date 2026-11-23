---
name: the-window-never-goes-through-a-prw-command
date: 2026-11-23
section: how-we-build
state: in force
---

# The window never goes through a `prw` command; `prw` commands are for agents.

The maintainer said on 2026-11-23 that `prw` commands are only for agents. The UI needs speed and reliability, so it
never reaches the backend through a terminal command.

The egui window talks to `prw serve` only through its local API (`/api/...`) and its app stream. Inside `prw serve` an
action runs as a Rust call in the same process. It never starts a `prw` subcommand. Outside programs (git, gh, claude,
open, the notifier) are started only by `core`, which owns the outside world.

Agents and PR Watch's own sessions keep `prw` commands, such as `ack`, `reply` and `report`. The one `prw` binary stays,
because the app's program is that binary (`prw window --app` and `prw serve --app`).

Held today by the code: `crates/window/src` starts no process. A test that keeps it so comes with the controls-list work.
