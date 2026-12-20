---
name: everything-pr-watch-writes-on-the-users-mac-has
date: 2026-10-28
section: how-we-build
state: in force
---

# Everything PR Watch writes on the user's Mac has one owner and a lifetime; logs hold today, archives a week (2026-10-28).

Whoever creates a file or folder under the state folder removes it when its PR, ticket, session or
update ends. A ticket's checkout goes once its PRs merged or closed and no session runs in it (its branch kept). A
review's background folder goes once its PR is merged or closed. An update's `.update-*` download goes once the update
ended. A log (actions.log, errors.log, errors-history.log, events.log, sessions.log, state-machine.log, the rest)
holds only today. Once a day each log moves to `archive/<name>-YYYY-MM-DD.log.gz`, and the days past "Keep logs for N
days" go (a setting, 7 by default). A session's own logs go with its folder N days after it ended (the shape is in
"Reuse what time has tested", 2026-10-29). The dev side's logs (dev/state/*.log, dev/sessions/) follow the same rule
in dev/state/archive/. One test lists every path PR Watch writes with its owner and lifetime, and fails on a path that
has none. The health check names the state folder's size and says so when it passes a limit. This replaces "kept 4
weeks" for the Sessions sheet's history, the same N days. Docker is one more place (2026-11-11). A session's service
build leaves its old image without a name. So the session's end (`prw-sessions`, `images::prune`) runs `docker image
prune -f` against the session's `DOCKER_HOST`, never `-a`, never `docker system prune`. Docker missing, down, failing
or slow changes nothing and shows nothing. The maintainer's own builds in the IDE stay theirs.

Why: on 2026-10-28, the maintainer's Mac froze (fseventsd at 70 GB on 32 GB, swap 68.5 of 69.6 GB, load 28 on 10
cores). They asked to remove worktrees when a PR merges to prevent a user disk leak. They asked to archive and compress logs daily, keeping only today's in actions.log. They set a configurable archive and sessions lifetime defaulting to one week, including dev logs. Found that night, 13 ticket checkouts
never removed (1.2 GB, some 5 days after their PRs merged). Also 18 `.update-*` folders since 2026-10-06 (50 MB),
review folders of merged PRs (220 MB) and logs with no limit.
