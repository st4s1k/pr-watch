# pr-watch

Not loaded by themselves, to keep every session small (the maintainer, 2026-10-06: "ok" to cutting the 165 KB of
WORK.md and DECISIONS.md that every session reread on every reply). Read before working here:

- **BUILDING.md**: the rules for building; the queues
  live in `~/.pr-watch-dev/queue/{app,bugs,tests,tools}/` on the `queue` branch.
- **DECISIONS.md**: the settled choices, one file each in `decisions/`. List the titles with
  `grep -n '^- \*\*' DECISIONS.md`, then open the files your work touches before deciding anything. Never reopen one
  without the maintainer.

The development tools (the queue runner, the dev board, specs, Claude's memory notes) live in `dev/`, never
shipped: `docs/development/dev-tools.md`. On another Mac: clone, then `prw-dev run setup` (its first build: `docs/development/dev-tools.md`, "Continue on another Mac").
