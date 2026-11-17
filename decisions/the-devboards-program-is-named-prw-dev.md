---
name: the-devboards-program-is-named-prw-dev
date: 2026-11-04
section: how-we-build
state: in force
---

# The devboard's program is named prw-dev (2026-11-04).

The crate, the binary, its command `run-queue.sh prw-dev`
and its state files carry the name, and its own commands run as `prw-dev run <command>`. The app stays "PR Watch
(Devboard)" and the window stays "the devboard". The folder `dev/board-window/` moves to `dev/devboard/` once the
old TypeScript has left that folder. Folded into tools item devboard-install. Why: the program holds more than the
board (progress, settle, topics, run). The maintainer: "I don't like board window name", then "prw-dev, go ahead".
