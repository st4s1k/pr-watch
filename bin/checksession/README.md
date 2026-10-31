# checksession

A required check of your PR that stays red gets its own session. At the threads' turn (`bin/threadcarry.py`), for each
PR of yours with Check pass (`investigate_checks`) on, each red required check is run again once per head by PR Watch
(`gh run rerun <run> --failed`; a check with no GitHub Actions run, or a rerun GitHub refused, skips this). A check
still red after its rerun starts `check-<ticket>-<repo>-<pr>` in the PR's dev worktree with the `pr-check` skill and
the check as its one job. It fixes, stages (`git add`) and runs `pr-watch-ctl.sh check-staged <repo> <pr> [--note
<file>]`: PR Watch keeps the fix as the PR's staged fixes and pushes it as it does `fixes-staged` (`bin/apppush/`). Or
`check-call <repo> <pr> "<why>"` when it is not the session's to fix: the call is the maintainer's.

One session per PR, once per head and check, never while another job holds the branch (`bin/branchhold/`: a start that
waits tries again at the next turn). A check green on its rerun starts nothing. Nothing is told into a running session.
The session is closed a minute after it ends; the worktree is the PR's own and stays.

## What it takes

- From core: `core.files`, `core.tmux` (close a window), `core.clock`.
- From `failingchecks`: the PR's record (the failing checks, the pass's reading, the reruns). From `branchhold`: the
  check job takes the branch and gives it back. From `sessions`: the session's name. From `guard` and `reviews`: its
  limits and its model (the "checks" row). From `settings`: Check pass. From `thread`: the PR's key and check ids.
- From apppush's api: `stage` (the staging and the hold on the push). From the top: `bin/pushfixes.py` (its
  `PUSH_TOP`), `bin/devhands.py` (Claude Code's window and the worktree), `bin/devstart.py`, `bin/ticketsession.py`,
  `bin/selfreview.py`, `bin/threadcarry.py`.

## What it gives

| Name | What it does |
|---|---|
| `due(config, now)` | the turn: reruns each red required check once, then claims a session for the first still red |
| `of(state_dir, repo, number)` | the PR's record |
| `on_it(state_dir, repo, number, now)` | the record while a session has the check (a start over 20 min old, or a window gone, is not on it) |
| `owner(config, repo, number)` | the card's owner line, `{id: "check:<name>", who, since}`, while a session is on it |
| `call(config, repo, number)` | the needs-your-call row of a check given back |
| `tidy(config, repo, open_numbers, now)` | closes a done session, forgets closed PRs (the watcher's step) |
| `checktell` | the module: a check's Actions run (`run_of`), its rerun (`rerun`, `rerun_of`) and the message your press sends (`resend`) |

## The file it writes

`checksessions.json`: `{"<repo>#<PR>": {"key": "<head7>@<check>", "check", "state": "starting" | "waits" | "started" |
"staged" | "call", "name", "session", "branch", "where", "at", "why"}}`. "waits": another job held the branch.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `record.py` | the file |
| `due.py` | the threads' turn: the rerun and the claim |
| `start.py` | the claim and the run (`start.py run <repo> <pr> <state folder>`) |
| `staged.py` | `check-staged` and `check-call` |
| `tools.py` | the session's fixed list of commands |
| `checktell.py` | a check's run, its rerun and your press's message |

Why: the maintainer, 2026-10-27, "Yes, PR Watch pushes", "Yes, the rule is for PR Watch's sessions", "Yes to both".
