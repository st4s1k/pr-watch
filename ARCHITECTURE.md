# Architecture

PR Watch has a plugin architecture: a small core, its hook points, and features as plugins. The core holds the
adapters to the outside world (GitHub, Jira, files, the clock, and Claude when its sessions move in), one module each,
each with a stand-in for tests: ports and adapters. The host offers the hook points; a feature plugs into them and
is tested alone on a test kit, in seconds. Three layers, calls go down only. The rule is in
[DECISIONS.md](DECISIONS.md) ("PR Watch has a plugin architecture"); the guard test `tests/test_layers.py` holds it.

## The map

```
   watcher            dashboard            app shell
   (pr-watchd,        (server, pages,      (install, update,
    watch-prs)         components)          setup, the ctl)
        \                  |                  /
         ---------------- features ---------------
   errors · merged · teamcomments · automerge · mainred · thread · settle · fixpush · failingchecks · health
             · myprs · tickets · guard · rebase · updates · settings · reviews · waits · (the rest)
                           |
         ----------------- core -------------------
   clock · commands · files · runlocks · log · github · git · jira · installed · reviewbody · words · host · fakes
```

| Layer | Where | May import |
|---|---|---|
| core | `bin/core/` | core only: it is the only part that touches the outside world, one module each |
| features | `bin/<name>/` with an `api.py` | core, its own modules, another feature's `api` only; never the top |
| top | every other file of `bin/` and `dashboard/` | anything, but a feature only through its `api` |

No two features import each other's `api` round in a circle. `tests/test_layers.py` names the file and line of an
import that goes up, into a feature's insides, or round in a circle.

## Core

| Module | Job | Its stand-in for tests |
|---|---|---|
| `clock.py` | now, stamps, "yesterday 14:41", "25 min"; `PR_WATCH_NOW` fixes it; the awake clock (`PR_WATCH_AWAKE`) | `fakes.Clock` |
| `commands.py` | another program's command (launchctl, ps, codesign …), `outside`: never raises for the program; 127 not there, 124 stopped | none yet: a test patches `commands.outside` (`prwatch.outside` for prwatch's callers) |
| `files.py` | a file written whole or not at all, one writer at a time (`locked`); a state file read, a broken one kept aside and said (`read_own`) | the kit's own state folder |
| `runlocks.py` | what runs now, told by lock files in the state folder: a check (`CHECK`), an update (`UPDATE`); one this process holds (`ours`) | a test's own state folder |
| `log.py` | one line per entry in a log of the state folder | the kit keeps the lines |
| `github.py` | the one place gh starts (`gh_run`, `gh`, `gh_text`; `once`: one try, for a hint), retries, a host out of reach, what a failure means; who gh posts as (`gh_login`, `login_problem`), a PR's address, a remote's host | `fakes.GitHub` |
| `git.py` | git in PR Watch's own clones and the reference folders: `run` never raises, `must` raises in git's words; gh's login for an https origin; a PR's head fetched; PR Watch's clone of a repo made with git's own tidy-up off (`clone_folder`, `own_clone`, `auto_gc_off`), the tidy-up run when PR Watch says (`tidy`) | none: a test runs git in a folder of its own |
| `jira.py` | where PR Watch's code reaches Jira (the jira-ticket skill's scripts still reach it themselves): your saved login (`saved`, `login`) and one REST call (`call`); `Refused` (401, 403) and `Failed` say what went wrong | `fakes.Jira` |
| `reviewbody.py` | what a review's body is when it is no person's say: a pr-review lock, the old guard's hold | none: plain text |
| `words.py` | words every part writes the same way: a place in a queue (`ordinal`: "1st", "2nd") | none: plain text |
| `installed.py` | where this copy is: its folder (`REPO_DIR`), the app it sits in (`APP`), the app's own folder (`APP_SUPPORT`), what no copy of it holds (`NOT_IN_COPY`) | none: plain values; a test names its config with `PR_WATCH_CONFIG` |
| `host.py` | the hook points and the services a feature uses | `tests/kit.py` |
| `fakes.py` | the stand-ins above | |

Not in core yet: the Claude sessions (tmux, claude; with the reviews' next part). The config's loading is the
settings feature's (`bin/settings/loading.py`), not core's: it fills in config.json's own defaults and each repo's
rule keys, and fires the `settings` point. The host's `config()` is wired to it (`prwatch.HOST`).

## The host and its hook points

A feature's `register(host)` hooks what it needs; turning a feature off is not registering it. Each hook point is a
written contract (`core/host.py`, `POINTS`):

| Point | When | A hook gets | It gives back |
|---|---|---|---|
| `check` | after each check of the watcher, its steps done | config, state folder, the time (a stamp) | nothing |
| `pr.changed` | a PR the watcher read changed since its last check | config, repo, PR, the PR before | nothing |
| `rebase.done` | pr-watch pushed a rebase of a PR of yours, skipped it, or only set its base (`bin/rebase/`) | config, repo, PR number, its result | nothing |
| `card.parts` | a PR's card is drawn | config, repo, PR | a list of parts |
| `routes` | the dashboard starts | nothing | `{(method, path): handler(request, state folder) -> (status, answer)}` |
| `settings` | the config is read | nothing | `{key: defaults}`: the config is filled in with them |
| `errors` | a failure is reported, or works again | `"report"` or `"recovered"`, then `prwatch.report`'s arguments | the record, or None |
| `errors.held` | a failure is about to be reported, before `errors` | `prwatch.report`'s arguments | True keeps it out (the network pause) |

`pr.changed` and `card.parts` have no hook yet: the cards' and the watcher's move-outs fire them. `check` gets the
PRs read too once the watcher's check moves (today each repo is read by `watch-prs.py`, a process of its own).

The services a feature uses, on the host: `clock()`, `config()`, `notify(config, text, …, critical=, at=)` (the rule
every part keeps: nothing while shut down; with Notifications off or outside the working hours only a critical
one), `github` (`gh`, `gh_text`, `once`), `jira` (`login`, `call`), `log(state_dir, line)`, and `report(…)` /
`recovered(…)` (the errors point).

## A feature

```
bin/<name>/
  __init__.py      one line
  api.py           register(host), and the few names other parts may use
  README.md        what it takes, what it gives, the files it owns
  <its modules>    one job each
  tests/           its tests on the test kit
```

`bin/errors/` is the first one and the pattern. A function that needs the host takes it first; `register(host)`
binds it (a hook is a small lambda over the host), so nothing hangs on a module-wide host and two hosts (the app's
and a test's) never meet.

A feature's own part of the page (`dashboard/ui/<part>/`) may stay out of the page until it shows:
`dashboard/pages.py` lists it in `LATER`, and the page asks for it with `GET /api/later?name=<part>` and adds its style
and code (My tickets' `ui/mytickets/`, added by `ui/tickettab/` when the tab opens). The gallery has it with every
other part. Its addresses the dashboard wires itself when they need facts from outside the plugin (`dashboard/mytickets.py`
gives `bin/tickets/` what is on each ticket, `bin/ticketfacts.py`, and `bin/ticketstart.py`'s acts: Start's session,
Build it's message). A turn after the check that needs them is hooked by the part that has them: the watcher calls
`ticketstart.register`, so a story's next subtask starts without the tab open, and My tickets' flow gets
`bin/ticketflow.py`'s facts there (the working hours, and whether a draft PR's private review left anything open).

## The test kit

`tests/kit.py`: the host with core's fakes. Plug a feature in, fire its points with fixture data, read what it did.

```python
from errors import api
from kit import Kit

kit = Kit(config={"notifications": True}, answers={("pr", "view"): {"number": 77}}).plug(api)
self.addCleanup(kit.close)
kit.report("watcher", "error", "web watch failed: HTTP 500")
kit.clock.move(minutes=11)
kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
kit.messages, kit.reported, kit.github.calls, kit.lines, kit.files()
```

No install, no dashboard, no Chrome, no other feature. The host's own tests: `tests/test_kit.py`.

## Typed contracts

A feature types its api as it moves: each function its api gives has types on its arguments and its answer, for the
Mac's Python 3.9 (`from __future__ import annotations`). Its own tests check them with `tests/typecheck.py`:
`untyped(api)` names a function without types, and pyright, a fast Python type checker, finds no fault in the
feature's modules (`tests/pyrightconfig.json`). pyright runs on this Mac only and is never shipped: a Mac without it
skips that check. `bin/health/` is the first typed feature.

## Tests by changed files

`tests/run.sh --changed <path>…` runs the tests that cover those files (`tests/changed.py`, this map read
backwards): a feature's file runs its own tests, those of each feature that imports its api, its older module
(`tests/test_<name>.py`) and each test module that imports it; a core file runs the kit's tests, every feature's
and each test module that imports core; a test file runs itself; another file runs `tests/test_<name>.py`, the
test modules that import it or name it (a script they run, `pr-watchd.py`), and its folder's tests (a page, a
component, the app). A file whose text a test reads runs that test too (`test_docs` for this page, DECISIONS.md and
each pointer into this page's headings). A source file also runs the guards (`test_architecture`, `test_layers`); a
source file that maps to no test runs everything. The tests job runs everything.

## The old middle

`bin/prwatch.py` is the old shared module, being taken apart. It keeps every name that moved (`prwatch.gh`,
`prwatch.report`, `prwatch.when` …) so its callers and tests go on as before, and it wires the app's host at its end
(`HOST`, `FEATURES`): core's services and each feature registered. A new feature with hooks goes into `FEATURES`
there (`errors`, `merged`, `teamcomments`, `automerge`, `netpause`, `mainred`, `tickets`, `settings`, `waits`); one that hooks
nothing (`thread`, `settle`, `fixpush`, `failingchecks`, `health`, `myprs`, `guard`, `rebase`, `updates`, `reviews`)
is used through its api alone.

Wave 1 of the move-outs (four built side by side, then merged):

- `bin/rebase/`: Auto-rebase, Rebase now, the PRs built on one and the conflict check. Left at the top:
  `bin/rebasenow.py` (the run's command line), `bin/conflictpass.py` (the conflict's short pass, a kind of the review
  sessions) and the private review's carry-over in `bin/selfcarry.py` (My PRs').
- `bin/updates/`: the look for a release, Update, the automatic update, the app's download and swap, the release
  cut. `bin/update.py` is only its command line. What the feature needs of the top comes in as a `Top`
  (`bin/updates/top.py`), which the app gives as `bin/updatetop.py`. Left at the top: `bin/jobfiles.py`,
  `bin/jobwait.py` (the running jobs, which the review sessions use), `bin/skillsync.py` (shared with Install) and
  `bin/updatestep.py` (the watcher's step).
- `bin/settings/`: the config's loading and defaults, the working hours, the rules and their check, Save's check, the
  lists' rows, the switches and their help; it hooks `routes` (`POST /api/rules/check`). Left at the top:
  `prwatch.save_config` (it needs the reviews' parts: a hook point when it moves), `bin/setup.py`'s `RULES` (the
  fields other parts keep) and `bin/claudedefaults.py` (it reads the reviews' sessions).
- `bin/reviews/`, part 1: a pass's steps, its status loop, the lock's body and the reviewing card, the PR's mark, the
  session's calls, the models, sessions.log, memory, switch-off and the record's reads. `bin/background.py` keeps
  `home`, `load` and `session_name` under its names. Left at the top: the queue, the starts, the turn, reopen and the
  tmux calls (`bin/background.py`), `bin/review-status.py`'s loop, `bin/readsnow.py`, `bin/startsoon.py`,
  `bin/sessionend.py`, `bin/rogue.py`: they move in its next part, with tmux in core first.

Next: the reviews' part 2; wave 2, my PRs' parts 2 to 4 and the cards; wave 3, the watcher, `server.py`'s routes and
`index.html` per feature, one after another: they are the host. Every step: no visible change.
