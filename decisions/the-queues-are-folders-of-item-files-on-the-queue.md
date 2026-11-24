---
name: the-queues-are-folders-of-item-files-on-the-queue
date: 2026-10-21
section: how-we-build
state: in force
---

# The queues are folders of item files on the queue branch.

Each lane (`app`, `bugs`, `tests`, `tools`) holds one
`<name>.item` file per queued item in `~/.pr-watch-dev/queue/<lane>/`. They are on the orphan branch `queue` (`~/.pr-watch-dev/queue/` is its
worktree, ignored by `main`). The folder `~/.pr-watch-dev/queue/done/<lane>/` holds shipped items with `Shipped: <sha>`, and
`~/.pr-watch-dev/queue/parked/<lane>/` holds parked or cut items with `Parked: <time> · <why>`. Adding, dropping,
parking or finishing an item commits and pushes on `queue` only (`run-queue.sh queue-add`, `queuedir`).
So `main` never moves for a queue change and two runners or sessions never clash on `WORK.md`.
Why: the maintainer (2026-10-21): "queue as a folder, ok"; then (2026-10-26): "why are you using work.md queue
instead of folder queues?", "yes" to finishing the migration of all four lanes to `dev/queue/<lane>/`.
