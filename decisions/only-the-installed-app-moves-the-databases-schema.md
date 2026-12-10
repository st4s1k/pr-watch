---
name: only-the-installed-app-moves-the-databases-schema
date: 2026-12-09
section: how-we-build
state: in force
---

# Only the installed app moves the database's schema; any other build that opens it stops on a mismatch (2026-12-09).

The installed app migrates `pr-watch.db`. No other opener migrates it. That covers the dev tools, a `prw` built from the
clone and a build from main. On a schema other than its own, it stops with a plain error and writes nothing. The shell's
`prw` is the installed app's own: `~/.local/bin/prw` links the bundle's `Contents/Resources/pr-watch/bin/prw`
(2026-12-10). So the dev chat and the dev tools always run the schema the app runs.

Why: on 2026-12-09 at 05:25, `prw-dev` was rebuilt from main. It opened the live database and moved it to schema 22,
while the installed app ran schema 20. Every check of the app failed for 7.5 hours, until the maintainer sent a
picture. On 2026-12-10 the shell's `prw` was still a build of 2026-12-06, older than the database, and its card read
failed. The bugs item of commit 9e5016e865 built the guard. Topic app-db-ahead.
