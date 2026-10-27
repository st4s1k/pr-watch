# sessions

Every session PR Watch starts is named by its job, ticket, repo and PR, from one table (`names.py`):
`<job>-<ticket>-<repo>-<pr>`, for example `fix-ABC-4951-team-repo-121`. The name is the tmux window and Claude Code's
session name. Messages for a PR go to the session the table names for it, not to one that shares a name.

- Jobs: `plan`, `build`, `review`, `fix`, `conflict`, `check`. `plan` and `build` name a ticket and no PR; the others
  name a PR.
- No PR: no PR part. No ticket: no ticket part (`fix-team-repo-201`). The ticket keeps its case, the rest is lower
  case, and any other character becomes `-` (tmux refuses `.` and `:`).
- A second session for the same job, ticket, repo and PR adds its round: `fix-ABC-4951-team-repo-121-2`. A fix
  session that Auto-fix starts again is round 2. Every name handed out is kept in `<state_dir>/sessionnames.json`, so a
  session that ended never gives its name to a later one, and a repo ending in `-12` never meets another repo's round.
- Sessions already running under an older name keep it until they end: `pr-watch+dev-<repo>-<n>` (fix),
  `pr-watch+dev-<repo>-<KEY>` (plan), `pr-watch-<repo>-<n>[-reopened]` (review). `read()` knows them, marked `old`.
- Windows that are not jobs keep their names, held here only: the review timer, a chat window (`pr-watch+chat-`) and
  the windows PR Watch opens for you to work in (`pr-watch+mine-`: yours, never ours).

## What it takes

- From core: `core.files` (`sessionnames.json` under its lock).

## What it gives

| Name | What it does |
|---|---|
| `make(job, repo, pr, ticket, round)` | the name for those parts; a round from 2 ends in `-<round>` |
| `new(state_dir, job, repo, pr, ticket)` | the next free name: the first is `make()`'s, then `-2`, `-3`… |
| `give_back(state_dir, name)` | takes a name back when its session never started, so the next one is not `-2` |
| `reserved(state_dir, job, repo, pr, ticket)` | `with … as name:` the same as `new()`, given back when the block raises, so a start that failed leaves no `-2` |
| `read(name, repos)` | `{job, ticket, repo, pr, round, old}`, or None for a name that is not PR Watch's; repo and PR need `repos` (the repos' names) |
| `ours(name)` | whether PR Watch started the session (a job, a chat, the timer), not you |
| `for_pr(rows, repos, repo, pr, jobs)` | the session row updated last that the table names for that repo and PR (`jobs`: fix, check, conflict) |
| `JOBS`, `TIMER`, `CHAT`, `MINE` | the jobs and the windows that are not jobs |

## The files it owns

- `<state_dir>/sessionnames.json` (and its `.lock`): `{"<name handed out>": 1}`.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `names.py` | the table: make, new, give_back, read, ours, for_pr |
