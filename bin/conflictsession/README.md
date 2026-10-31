# conflictsession

A conflict with main gets its own session. Solve on a PR's conflict row, or "Solve conflicts by itself" at the watcher's
check, claims a start for the conflict (main's first 7 and the PR's head, once). PR Watch takes the PR's branch
(`bin/branchhold/`: one job at a time), rebases it in a worktree of its own with `git rerere` on, and then:

- the rebase goes through, a resolution seen before replayed: pushed, no session;
- files conflict: `conflict-<ticket>-<repo>-<pr>` starts in that worktree with the `pr-conflict` skill. It solves, stages
  (`git add`) and runs `pr-watch-ctl.sh conflicts-solved <repo> <pr>`. PR Watch continues the rebase and pushes with a
  lease (a commit after that conflicts again: told, the session goes on); or `conflicts-call <repo> <pr> "<why>"` when
  the code and the PR do not say which side wins: the rebase is abandoned and the call is the maintainer's.

Nothing is handed into a running session, and no suggestion pass runs on your own PR. A push refused (the branch moved on
GitHub) is a call, never an overwrite. The session is closed a minute after it ends and its worktree goes.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.tmux` (close a window), `core.clock`,
  `core.log`, `core.installed` (PR Watch's folder).
- From the rebase feature's api: `conflict_start`, `conflict_solved`, `conflict_drop`, `conflict_folder` (the rebase and
  its push, `bin/rebase/conflictrebase.py`), `default_branch`. From `branchhold`: the conflict job takes the branch and
  gives it back. From `sessions`: the session's name. From `guard` and `reviews`: its limits and its model.
- From `myprs`' api: `selfcarry` (the private review after the push).
- From the top, as a `Top` (`core/sessiontop.py`; the app's is `SESSION_TOP` in `bin/devhands.py`, which the check
  session takes too): the host (the rebase's calls), `Refused`, `spawn` (the start's own process), `watched`,
  `branch_of`, `review`, `ticket_key`, `rules` (the session's permission flags), `ready` and `launch` (Claude Code's
  window).

## What it gives

| Name | What it does |
|---|---|
| `claim(top, config, repo, pr, key, now)` | keeps the start "starting" for the conflict `key` and has the top spawn its run |
| `run(top, config, repo, number, now)` | the start: the rebase, then the session when files conflict |
| `solved(top, config, repo, number, session)` | `conflicts-solved`: the rebase continued and pushed with a lease |
| `give_up(config, repo, number, session, why)` | `conflicts-call`: the rebase abandoned, a call for the maintainer |
| `USAGE` | what `conflicts-solved` and `conflicts-call` print when said wrong |
| `Top` | the shape of what it takes of the top (`core/sessiontop.py`) |
| `on_it(config, repo, number, now)` | the record while a session has the PR's conflict (whatever main did since: it finishes the conflict it started for), else None: a start over 20 min old, or a window gone, is not on it |
| `card(record)` | the conflict row's `{who, at}` while the session is on it |
| `call(config, repo, number)` | the needs-your-call row of a conflict given back or not pushed |
| `tidy(config, repo, open_numbers, now)` | closes a done session, forgets closed PRs (the watcher's step, also with the switch off) |
| `of(state_dir, repo, number)` | the PR's record |

## The file it writes

`conflictsessions.json`: `{"<repo>#<PR>": {"key": "<main7>@<head>", "state": "starting" | "waits" | "started" | "solved" |
"call", "name", "session", "branch", "where", "at", "why"}}`. "waits": another job held the branch; the next check tries
again.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `record.py` | the file |
| `start.py` | the claim and the run (the top runs it: `bin/devhands.py run conflict <repo> <pr> <state folder>`) |
| `solved.py` | `conflicts-solved` and `conflicts-call` (the top runs them: `bin/devhands.py conflict solved\|call …`) |
| `tools.py` | the session's skill, its two words and its Bash rules; the top makes the flags |
