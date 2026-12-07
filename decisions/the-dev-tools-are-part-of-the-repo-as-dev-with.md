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

Then (2026-11-22): no public copy and no filtered export. This repository itself goes public once its history is
rewritten with git filter-repo and no internal name is left in any version. No date: only when the app satisfies the
maintainer. Why: the maintainer, 2026-11-22: "it will be the same repo just made public, after we sanitize it".
Then (2026-11-22): the ticket board moves from `plugins/ticketboard/` to `dev/ticketboard/`, outside the workspace like
`dev/board-window`, on the private origin and never in a release. It is a tool of its own. It has its own binary `ticketboard`,
its own Jira client over `~/.config/jira/credentials`, its own config and its own folder of exports. It makes no `prw`
call and shares no file with PR Watch. `prw-dev run setup ticketboard` builds and links it. Why: the maintainer,
2026-11-22: "I want this to be a separate tool, isolated, independent", "keep it local".
Then (2026-12-07): the general parts of the memory notes and `~/.claude/CLAUDE.md` are in git too, as `dev/user-rules/`
and `dev/user-claude.md`. `prw-dev run setup user-rules` links them into `~/.claude`, so another Mac gets them from the
same setup run. Was: `~/.claude/CLAUDE.md` was a file on this Mac only, in no git. Why: at about 11:56 the maintainer
asked for the general notes in every Claude Code session, and at 15:39 picked "Link it from git" for
`~/.claude/CLAUDE.md` ([global-memory-2]). The cost is that an edit to `~/.claude/CLAUDE.md` is a pr-watch commit, and
the history rewrite before the repository goes public covers these files too.
