---
name: the-dev-tools-are-part-of-the-repo-as-dev-with
date: 2026-10-05
section: how-we-build
state: in force
---

# The dev tools are part of the repo, as `dev/`, with every commit kept.

pr-watch-tools moved in as `dev/` by one
commit that moved every file, merged with its whole history; the ticket board likewise as `plugins/ticketboard/`.
Every folder the tools use comes from where the clone is. `dev/` is the tools root, and the work folders sit together
in `../pr-watch-work/` (dev, bugs, fix, test, tools ...). `dev/setup.sh` makes a new Mac ready. It sets up the work
folders, the runner's state from `dev/defaults/`, its LaunchAgent, the dev board and Claude's memory notes in
`dev/memory/`. The app never ships `dev/` or `plugins/`. A tools item builds in `../pr-watch-work/tools`, lands on
main and is pushed; a change only under `dev/` makes no release. History is not rewritten, because the host is the
company's own. A public copy is a later filtered export ("Later" in WORK.md). Only the current files are kept free of
company and personal names. It replaces 2026-10-05's "pr watch tools has no repo, only local, let's keep it that way".
Why: the maintainer, 2026-10-13: "I want to be able to continue development from any github host or machine, so
pr-watch-tools has to become part of the repo", then "Keep every commit"; "yes group them" (the work folders); "what
if I clone the main repo, how do I continue work" (setup.sh); "Into pr-watch" (the ticket board); "In the repo" (the
memory notes).
