# pr-watch

Not loaded by themselves, to keep every session small, after cutting the 165 KB of WORK.md and DECISIONS.md that sessions reread on every reply (2026-10-06). Read before working here.

- **BUILDING.md**: the rules for building; the queues
  live in `~/.pr-watch-dev/queue/{app,bugs,tests,tools}/` on the `queue` branch.
- **DECISIONS.md**: the settled choices, one file each in `decisions/`. List the titles in force with
  `sed -n '/\[(Retired/!s/^- \*\*\[\(.*\)\](decisions.*/\1/p' DECISIONS.md`. A title's file:
  `grep -lF "<some words of the title>" decisions/*.md`. Open the files your work touches before deciding anything.
  Never reopen one without the maintainer.

The development tools (the queue runner, the dev board, specs, Claude's memory notes) live in `dev/`, never
shipped: `docs/development/dev-tools.md`. On another Mac: clone, then `prw-dev run setup` (its first build: `docs/development/dev-tools.md`, "Continue on another Mac").
