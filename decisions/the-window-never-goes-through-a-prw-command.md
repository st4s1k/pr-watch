---
name: the-window-never-goes-through-a-prw-command
date: 2026-11-23
section: how-we-build
state: in force
---

# The window never goes through a command: it calls the Rust code in its own process (2026-12-01).

The maintainer said on 2026-11-23 that `prw` commands are only for agents. The UI needs speed and reliability, so it
never reaches the backend through a terminal command.

The egui window and the loops are one process. An action runs as a Rust call in that process. It never starts a
`prw` or `dlvr` command and goes through no local API ("There is no server"). Outside programs (git, gh, claude,
open, the notifier) are started only by `core`, which owns the outside world.

Agents and PR Watch's own sessions keep commands, such as `ack`, `reply` and `report`: `prw` for reviews, `dlvr` for
My PRs and My tickets ("Two tools, kept apart in the code").
Was: the window talked to `prw serve` only through its local API (`/api/...`) and its app stream.
The one `prw` binary stayed, because the app's program was that binary.
Then (2026-12-01): the maintainer chose one process and no server, so the local API and `prw serve` go away.

Held today by the code: `crates/window/src` starts no process. A test that keeps it so comes with the controls-list work.
