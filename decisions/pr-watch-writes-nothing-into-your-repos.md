---
name: pr-watch-writes-nothing-into-your-repos
date: 2026-09-28
section: product
state: in force
---

# pr-watch writes nothing into your repos.

The PR list for Claude sessions you open is one hook in
`~/.claude/settings.json` that finds the repo by its git origin. Backups of files it edits go to
`<state_dir>/backups/`. Its own copies keep `.claude/` out of git. Its session on a ticket you start works in PR
Watch's own clone, never your checkout. Its writes are a branch of its own and a ready PR on origin, and Build it's
one Jira move. Why: the maintainer: "I don't want the user to accidentally commit .claude".
