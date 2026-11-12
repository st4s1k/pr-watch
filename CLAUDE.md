# pr-watch

Not loaded by themselves, to keep every session small (the maintainer, 2026-10-06: "ok" to cutting the 165 KB of
WORK.md and DECISIONS.md that every session reread on every reply). Read before working here:

- **WORK.md**: "Resume here" and "Rules for building"; the queues
  live in `dev/queue/{app,bugs,tests,tools}/` on the `queue` branch.
- **DECISIONS.md**: the settled choices. List them with `grep -n '^- \*\*' DECISIONS.md`, then read in full the ones
  your work touches before deciding anything. Never reopen one without the maintainer.

The development tools (the queue runner, the dev board, specs, Claude's memory notes) live in `dev/`, never
shipped: `dev/README.md`. On another Mac: clone, then `prw-dev run setup` (its first build: `dev/README.md`, "Continue on another Mac").
