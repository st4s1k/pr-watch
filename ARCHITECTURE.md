# Architecture

PR Watch has a plugin architecture: a small core, its hook points, and features as plugins. The core holds the
adapters to the outside world (GitHub, Jira, files, the clock, tmux and Claude Code), one module each,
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
   errors · merged · teamcomments · automerge · mainred · oldstate · thread · settle · fixpush · failingchecks · health
             · myprs · tickets · guard · rebase · updates · settings · reviews · waits · phone · refs · reviewask · handed
             · sessions · checksteps · chat · cards · devsession · skills · activity · terminal · branchhold · apppush · conflictsession · checksession · logs · statefolder
             · (the rest)
                           |
         ----------------- core -------------------
   clock · commands · files · runlocks · log · github · callnames · ghreads · git · jira · installed · reviewbody · words
     · sidebyside · checkstate · reviewdecision · sessionfile · caller · tools · tmux · sessionenv · dockerenv · paneinput
     · messenger · ownmodes · moved · host · fakes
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
| `alive.py` | is a process running, by the live rule (`alive_pid`, `alive_pids`, `alive`): one ps call, its start is the one kept, not on its way out; `None` when ps fails; the one place that calls `os.kill(pid, 0)` | none: tests run real child processes |
| `files.py` | a file written whole or not at all, one writer at a time (`locked`); a state file read, a broken one kept aside and said (`read_own`) | the kit's own state folder |
| `runlocks.py` | what runs now, told by lock files in the state folder: a check (`CHECK`), an update (`UPDATE`); one this process holds (`ours`) | a test's own state folder |
| `log.py` | one line per entry in a log of the state folder; a log line in plain words (`describe`) | the kit keeps the lines |
| `github.py` | the one place gh starts (`gh_run`, `gh`, `gh_text`; `once`: one try, for a hint), retries, every call named and timed (`record_into`, `CALLS`), a host out of reach, what a failure means; who gh posts as (`gh_login`, `login_problem`), a PR's address, a remote's host | `fakes.GitHub` |
| `callnames.py` | what a gh call is called on the check's panel (`of`): "PR list", "main branch CI", "reviews" | none: plain text |
| `ghreads.py` | GitHub's kept reads: a plain REST read asked with the ETag of its last answer, GitHub's 304 the kept answer (`conditional`); kept in the state folder the top gives (prwatch wires `github.KEPT`) | none: a test gives a state folder of its own, and the sandbox's fake gh answers `-i` and `If-None-Match` |
| `git.py` | git in PR Watch's own clones and the reference folders: `run` never raises, `must` raises in git's words; gh's login for an https origin; a PR's head fetched; PR Watch's clone of a repo made with git's own tidy-up off (`clone_folder`, `own_clone`, `auto_gc_off`), the tidy-up run when PR Watch says (`tidy`) | none: a test runs git in a folder of its own |
| `jira.py` | where PR Watch's code reaches Jira (the jira-ticket skill's scripts still reach it themselves): your saved login (`saved`, `login`) one REST call (`call`) and the paged search (`pages`); `Refused` (401, 403) and `Failed` say what went wrong | `fakes.Jira` |
| `reviewbody.py` | what a review's body is when it is no person's say: a pr-review lock, the old guard's hold, the fix session's push note (`PUSH_NOTE`) | none: plain text |
| `words.py` | words every part writes the same way: a place in a queue (`ordinal`: "1st", "2nd") | none: plain text |
| `sidebyside.py` | calls side by side, their answers in order; the first failure stops the calls not started (`answers`) | none: a test gives calls of its own |
| `checkstate.py` | a check's state in one word, red, running or green, for a check run or a commit status (`of`); a PR's checks and their summary (`contexts`, `ci_of`); the repo's own Stale main check (`stale_main_of`) | none: plain values |
| `reviewdecision.py` | which of a reviewer's reviews GitHub counts (`decisive_of`), and the approval a lock took out of the count (`dropped_by`) | none: plain values |
| `sessionfile.py` | what a Claude Code session's own log says: the steps it refused (`refused_steps`), its actions and usage (`tally`), the question its last words ask (`question`) | none: a test writes a log of its own in a temporary folder |
| `tools.py` | where tmux and Claude Code are (`find`): `$PR_WATCH_TMUX` / `$PR_WATCH_CLAUDE`, PATH, Homebrew's places, `~/.local/bin` | none: a test sets `PR_WATCH_CLAUDE`, or patches `tools.find` |
| `tmux.py` | tmux on pr-watch's own server (`-L pr-watch`), from your home folder: one call (`run`), the server a session runs on, how it ended, alive, kill (also on the default server an older version used), the attach command | `fakes.Tmux`, in place of `tmux.run` |
| `sessionenv.py` | a background session's environment: tmux's `-e` pairs (its name, the config file the top gives, its PATH, no bytecode, gh opening no page), and a spawned process's without a session's marks | none: plain values |
| `sessiontop.py` | what the check session and the conflict session need of the top, as one `Top` (the host, apppush's Top, the worktree and the window, the permission flags, the ticket in a name, the private review after the rebase's push): the twins take the same shape | none: a contract; a test gives its own Top |
| `dockerenv.py` | a session's own Docker config in the state folder: yours without `credsStore: desktop` (macOS asks "tmux would like to access data from other apps"), saved logins read from the keychain, a stand-in `docker-credential-desktop` first on the PATH forwarding to osxkeychain (Jib reads ~/.docker whatever DOCKER_CONFIG says), DOCKER_HOST from your current context; your Docker config is given back to what a session spawns or opens (`open` stand-in, `sessionenv.outside`) | none: files in a temporary folder |
| `paneinput.py` | a message typed into a Claude Code window and seen sent: one bracketed paste, Enter once it shows, sent once the input line no longer holds it or the session's log got it | `fakes.Tmux`; a test patches `paneinput.screen` |
| `messenger.py` | one message to one of your Claude sessions, to its own socket, by one short `claude -p` run; Claude Code's session list, the model's flags and the told session's permission mode come in as arguments (`reviews.send` wires them) | a test sets `PR_WATCH_CLAUDE` to a script of its own, or patches `reviews.send` |
| `ownmodes.py` | the permission mode each session PR Watch started runs in, kept at its launch (`<state_dir>/sessionmodes/<id>`), so the messenger runs in it and Claude Code holds no message to it | none: a test gives its own state folder |
| `caller.py` | the Claude session that runs a pr-watch command, found by its process (`who`); Claude Code's session list comes in as an argument (`Sessions`: `bin/health/`'s api) | none: a test gives its own process table and session list |
| `installed.py` | where this copy is: its folder (`REPO_DIR`), the app it sits in (`APP`), what no copy of it holds (`NOT_IN_COPY`) | none: plain values |
| `home.py` | where the config file and the state folder are: `~/.pr-watch`, or the file `PR_WATCH_CONFIG` names (`override`); the one reader of that variable | none: a test sets `HOME` or `PR_WATCH_CONFIG` |
| `moved.py` | a plugin's modules moved in whole, reached by name through its api (`reach`: the api's `__getattr__`) until the api narrows | none: plain modules |
| `movehome.py` | where an install not yet moved kept its config and state (the loaded watcher's config, Application Support, the checkout's `config.json`); the only file that names them | none: a test gives its own home and a fake `launchctl` |
| `host.py` | the hook points and the services a feature uses | `tests/kit.py` |
| `fakes.py` | the stand-ins above | |

The config's loading is the settings feature's (`bin/settings/loading.py`), not core's: it fills in config.json's own defaults and each repo's
rule keys, and fires the `settings` point. The host's `config()` is wired to it (`prwatch.HOST`).

## The host and its hook points

A feature's `register(host)` hooks what it needs; turning a feature off is not registering it. Each hook point is a
written contract (`core/host.py`, `POINTS`):

| Point | When | A hook gets | It gives back |
|---|---|---|---|
| `check.start` | a check of the watcher starts, before it writes a line | config, state folder, the time (a stamp) | nothing |
| `check` | after each check of the watcher, its steps done | config, state folder, the time (a stamp) | nothing |
| `pr.changed` | a PR the watcher read changed since its last check | config, repo, PR, the PR before | nothing |
| `card.parts` | a PR's card is drawn | config, repo, PR | a list of parts |
| `routes` | the dashboard starts | nothing | `{(method, path): handler(request, state folder) -> (status, answer)}` |
| `settings` | the config is read | nothing | `{key: defaults}`: the config is filled in with them |
| `save.compare` | a Save compares config.json before and after (`bin/settings/save.py`) | the config, as the hook before gave it | that config with the feature's keys as its parts read them (the reviews: each kind's model and effort) |
| `save.done` | a Save changed config.json (`bin/settings/save.py`) | the config as it reads after, each change (key, old, new) | nothing (the reviews drop what a switch turned off stops) |
| `errors` | a failure is reported, or works again | `"report"` or `"recovered"`, then `prwatch.report`'s arguments | the record, or None |
| `errors.held` | a failure is about to be reported, before `errors` | `prwatch.report`'s arguments | True keeps it out (the network pause) |
| `report.filed` | a session filed `pr-watch-ctl.sh report` (`bin/errors/ctl.py`) | config, the record, the words reported, the window it ran in (`PR_WATCH_BACKGROUND`, `""` for none) | nothing (a private review's goes to its ticket's session: `bin/reporttell.py`) |

### A plugin's own points

A plugin's `api.py` may offer points of its own in `POINTS`, each named after it: `rebase.done` (pr-watch pushed a
rebase of a PR of yours, skipped it, or only set its base; hook gets config, repo, PR number, its result; gives nothing)
is in `bin/rebase/api.py`. The host takes them when it plugs the plugin (`Host.plug`), so a point exists only while its
plugin is plugged. An add-on names the plugins it needs in `NEEDS`: `plug` takes them in need order, and one whose
need is not plugged is skipped. The layers test (`tests/layers.py`) holds three rules: an add-on imports and hooks
only what it needs, needs go two levels deep at most, and needs never go round.

`pr.changed` and `card.parts` have no hook yet: the cards' and the watcher's move-outs fire them. `check` gets the
PRs read too once the watcher's check moves (today each repo is read by `watch-prs.py`, a process of its own).

The services a feature uses, on the host: `clock()`, `config()`, `notify(config, text, …, critical=, at=)` (the rule
every part keeps: nothing while shut down; with Notifications off or outside the working hours only a critical
one), `github` (`gh`, `gh_text`, `once`), `jira` (`login`, `call`), `log(state_dir, line)` (actions.log; a third
argument names another log of the state folder, `core/log.py`'s `SETTINGS_LOG`), and `report(…)` /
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

A page part's looks come from `dashboard/ui/tokens.css`: a corner is `--row-corner` or `--radius-…`, a tint a `--tint-…`
token. A list row's hover, picked, lit and opened look is set only in `dashboard/ui/rowstate/`. The raw corner and tint
lists in `tests/architecture.json` only shrink.

A feature's own part of the page (`dashboard/ui/<part>/`) may stay out of the page until it shows:
`dashboard/pages.py` lists it in `LATER`, and the page asks for it with `GET /api/later?name=<part>` and adds its style
and code (My tickets' `ui/mytickets/`, added by `ui/tickettab/` when the tab opens). The gallery has it with every
other part. Its addresses the dashboard wires itself when they need facts from outside the plugin (`dashboard/mytickets.py`
gives `bin/tickets/` what is on each ticket, `bin/ticketfacts.py`, and `bin/ticketstart.py`'s acts: Start's session,
Build it's message). A turn after the check that needs them is hooked by the part that has them: the watcher calls
`ticketstart.register`, so a story's next subtask starts without the tab open, and My tickets' flow gets
`bin/tickets/ticketflow.py`'s facts there (the working hours, and whether a draft PR's private review left anything open).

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

An add-on's tests: `kit.offer(need_api).plug(addon_api)` (the need stands in without running), then
`kit.fire("reviews.step", …)` for its points.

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
each pointer into this page's headings; `test_architecture` for this page's files and DECISIONS.md). A source file also runs the guards (`test_architecture`, `test_layers`); a
source file that maps to no test runs everything. The tests job runs everything.

## The old middle

`bin/prwatch.py` is the old shared module, being taken apart. It keeps every name that moved (`prwatch.gh`,
`prwatch.report`, `prwatch.when` …) so its callers and tests go on as before, and it wires the app's host at its end
(`HOST`, `FEATURES`): core's services and each feature registered. A new feature with hooks goes into `FEATURES`
there (`errors`, `merged`, `teamcomments`, `automerge`, `netpause`, `mainred`, `oldstate`, `tickets`, `settings`, `waits`,
`updates`, `checksteps`); `reviews` registers after them, given what it takes of the top (`register(HOST, switch_rows)`: which PRs
each switch stops). `chat` (a reusable chat that any use drives by a `Spec` in code: `bin/chat/README.md`) is registered by the watcher with what it
reaches outside (`bin/chatstart.py`: `register(host, acts)`). One that hooks nothing (`thread`, `settle`, `fixpush`, `failingchecks`, `health`, `selfcheck`, `myprs`,
`guard`, `rebase`, `shortpasses`, `reviewask`, `handed`, `sessions`, `branchhold`, `apppush`, `conflictsession`, `checksession`) is used through its api alone. `ticketchat` (a ticket's group on My PRs has a chat with the ticket's own session, which it borrows through the chat part's `Spec.borrow`: `bin/ticketchat/README.md`) hooks nothing: its spec joins `bin/chatuses.py`, and the ticket's commands show in its chat (`bin/ticketchatmirror.py`).

Wave 1 of the move-outs (four built side by side, then merged):

- `bin/rebase/`: Auto-rebase, Rebase now, the PRs built on one and the conflict check. Left at the top:
  `bin/rebasenow.py` (the run's command line) and (now in `bin/myprs/`) the private review's carry-over, `selfcarry.py`.
  The conflict's short pass followed it in "rebase, the rest". `bin/rebase/conflictrebase.py` is the rebase of a
  conflict with main for its conflict session (`bin/conflictsession/`: Solve, the session's two words, the tidy-up).
- `bin/updates/`: the look for a release, Update, the automatic update, the app's download and swap, the release
  cut, and What's new (its sections and the release it last showed; it hooks `routes`, `GET /api/whatsnew`).
  `bin/update.py` is only its command line. What the feature needs of the top comes in as a `Top`
  (`bin/updates/top.py`), which the app gives as `bin/updatetop.py`. The running jobs, which the review sessions use,
  went to `bin/reviews/` (`jobfiles.py`, `jobwait.py`). Left at the top: `bin/skillsync.py` (shared with Install) and
  `bin/updatestep.py` (the watcher's step).
- `bin/settings/`: the config's loading and defaults, the working hours, the rules and their check, Save's check, the
  lists' rows, the switches and their help; it hooks `routes` (`POST /api/rules/check`). Save itself followed in the
  reviews' part 2 (`save.py`): it fires `save.compare` and `save.done`, which the reviews hook, so settings imports
  nothing of the reviews (the reviews' queue will read the settings' rules). Left at the top: `bin/setup.py`'s
  `RULES` (the fields other parts keep).
- `bin/reviews/`, part 1: a pass's steps, its status loop, the lock's body and the reviewing card, the PR's mark, the
  session's calls, the models, sessions.log, memory, switch-off and the record's reads. `bin/background.py` keeps
  `home`, `load` and `session_name` under its names. Its part 2 moves the sessions, in five builds; the first put the
  tmux and claude calls in core (`core/tools.py`, `core/tmux.py` with its stand-in `fakes.Tmux`) with the messenger,
  the window's input and a session's environment, and gives `send` (a message to one of your Claude sessions). The
  second moved Save into `bin/settings/` and hooks its two points (`register()`), and took in Claude Code's own model
  and effort (`claudedefaults.py`, `claude_defaults`). The third took in the sessions' files: the running jobs and
  their links (`jobfiles.py`), a job's end for a waiting update (`jobwait.py`), a first prompt (`firstprompt.py`),
  what a running review reads (`readsnow.py`), a start between two checks (`startsoon.py`), a finished window's end
  (`sessionend.py`) and the rogue sessions (`rogue.py`). What they need of the top comes in as a `Top`
  (`bin/reviews/top.py`), which the app gives as `bin/reviewstop.py`; their old names at the top are bound to it for
  their callers, and `bin/jobwait.py` keeps its command line, whose path an older install runs. The fourth took in
  the queue (`queue.py`, `queueorder.py`), the start step (`startstep.py`, `startpick.py`), one session's start
  (`launch.py`), a pass's folder and end (`folders.py`, `passend.py`), the sessions' turn (`turn.py`) and whether
  sessions may start (`ready.py`). What they need of the top is the Top's `QueueTop` (`bin/reviews/topqueue.py`),
  which the app gives from `bin/queuetop.py`; `bin/background.py` keeps their old names, bound to it. Left at the top:
  Stop and Close, Review now, reopen, the review timer and the listing (`bin/background.py`) and
  `bin/review-status.py`'s loop: they move in its last build.

The short passes (`bin/shortpasses/`): the kinds' table, their commands as `watch-prs.py` runs them, a pass decided
as an event and the looks, a step of the watcher's check. Each kind registers in the table, and its own pass stays
with its feature. The top registers both kinds (`bin/shortpass.py`, which keeps the table's old names for their
callers): the conflict pass, moved into `bin/rebase/`, built with the host and the `Top`; the failing-check pass until
it moves. What the plugin takes of the top comes in as a `Top` (`bin/shortpasses/top.py`), which the app gives as
`bin/shorttop.py`.

Open on your phone (`bin/phone/`): the network and the second listener, the QR code, the one-time cleanup of the
rule an older release left in the old VPN, and Settings' switch and answer, which it serves through `routes`. The
dashboard registers it itself, `register(host, top)`, and keeps what it gives back: the listener serves the
dashboard's own handler, and who may come in asks it. Its `Top` (`bin/phone/top.py`) is the dashboard's parts
(`dashboard/server.py`): the settings now, the port, the token, the handler and config.json's reads and save.
`bin/phonectl.py` is uninstall's command line (`phonectl.py off`).

The reference repos (`bin/refs/`): which they are, their fetch and what a pass reads of them, and Settings' list and
Fetch now, which it serves through `routes`. The dashboard registers it, `register(host, settings)`, with its settings
now. `bin/refs.py` stays the command line sessions, skills and their permission rules name (`refs.py sync`, `grep`,
`show`): it runs the plugin's on the app's host.

Next: the move-outs in "Where each file goes", below. Every step: no visible change.

## Where each file goes

Each Python file at the top of `bin/` and `dashboard/` has a row: its part, and the move-out that takes it there.
On 2026-10-13 they were 159 in `bin/` and 26 in `dashboard/`; on 2026-10-23, after the move below, 154 and 23. A
part is `bin/core/`, a plugin's folder, or the host. The host is the watcher, the server, the pages and the app shell:
they stay at the top and only wire. A move-out takes its files' rows out. A new file goes into its plugin, or gets a
row here. `tests/test_architecture.py` fails a file with no row, and a row with no file.

| File | Part | Move-out |
|---|---|---|
| `bin/answerclock.py` | `bin/devsession/` | the dev session |
| `bin/answers.py` | `bin/devsession/` | the dev session |
| `bin/autohandled.py` | `bin/reviews/` | reviews, the rest |
| `bin/autotakes.py` | `bin/reviews/` | reviews, the rest |
| `bin/background.py` | `bin/reviews/` | reviews into a plugin, part 2 |
| `bin/buildwait.py` | `bin/guard/` | the guard, the rest |
| `bin/busyfront.py` | `bin/reviews/` | reviews, the rest |
| `bin/cardread.py` | `bin/cards/` | wave 2 (cards) |
| `bin/chatctl.py` | the host | none: it stays (the top of `bin/chat/`'s command) |
| `bin/chatreadsctl.py` | the host | none: it stays (the top of `bin/chatreads/`'s command: the reading words of a chat's session) |
| `bin/chatstart.py` | the host | none: it stays (the top of `bin/chat/`: what its session does outside) |
| `bin/chatuses.py` | the host | none: it stays (the list of the chat's uses and their specs) |
| `bin/checkpass.py` | `bin/failingchecks/` | failing checks, the rest |
| `bin/claims.py` | `bin/devsession/` | the dev session |
| `bin/claudeupdate.py` | `bin/devsession/` | the dev session |
| `bin/clonetidy.py` | `bin/reviews/` | reviews, the rest |
| `bin/closedpr.py` | `bin/devsession/` | the dev session |
| `bin/codeswap.py` | the host | none: it stays |
| `bin/commentreport.py` | `bin/teamcomments/` | team comments, the rest |
| `bin/devcheckouts.py` | `bin/devsession/` | the dev session |
| `bin/devend.py` | `bin/devsession/` | the dev session; its DevTop stays at the top |
| `bin/devhands.py` | `bin/devsession/` | the dev session; its SessionTop (the check and conflict sessions' Top) stays at the top |
| `bin/devintro.py` | `bin/devsession/` | the dev session |
| `bin/devstart.py` | `bin/devsession/` | the dev session |
| `bin/devtell.py` | `bin/devsession/` | the dev session |
| `bin/duringpass.py` | `bin/reviews/` | reviews, the rest |
| `bin/errorsctl.py` | the host | none: it stays |
| `bin/eventnews.py` | the host | wave 3 (the watcher) |
| `bin/extras.py` | `bin/skills/` | skills, the rest |
| `bin/firstprompt.py` | `bin/reviews/` | reviews into a plugin, part 2: its old names, until their callers move |
| `bin/fixmove.py` | `bin/devsession/` | the dev session |
| `bin/fixname.py` | `bin/devsession/` | the dev session |
| `bin/fixplace.py` | `bin/thread/` | the threads, the rest |
| `bin/fixsession.py` | `bin/devsession/` | the dev session |
| `bin/fixtools.py` | `bin/guard/` | the guard, the rest |
| `bin/follow.py` | the host | wave 3 (the watcher) |
| `bin/handchange.py` | `bin/handed/` | handed changes, the rest |
| `bin/handgrants.py` | `bin/handed/` | handed changes, the rest |
| `bin/healthctl.py` | the host | none: it stays |
| `bin/heldmine.py` | `bin/planusage/` | plan usage, the rest |
| `bin/jobfiles.py` | `bin/reviews/` | reviews into a plugin, part 2: its old names, until their callers move |
| `bin/jobwait.py` | the host | none: its command line stays, an older install runs it by its path |
| `bin/limitsaid.py` | `bin/reviews/` | reviews, the rest |
| `bin/localreview.py` | `bin/myprs/` | wave 2 (My PRs) |
| `bin/locksleft.py` | `bin/reviews/` | reviews, the rest |
| `bin/mergefacts.py` | `bin/automerge/` | Merge, the rest |
| `bin/mineevent.py` | `bin/myprs/` | My PRs, the rest |
| `bin/minereview.py` | `bin/myprs/` | My PRs, the rest |
| `bin/minesteps.py` | `bin/myprs/` | My PRs, the rest |
| `bin/neededtell.py` | `bin/newticket/` | New ticket, the rest |
| `bin/needsyou.py` | `bin/myprs/` | My PRs, the rest |
| `bin/netpasses.py` | `bin/netpause/` | the network pause, the rest |
| `bin/newerreview.py` | `bin/reviews/` | reviews, the rest |
| `bin/nowhook.py` | the host | none: it stays (the old path of `bin/devsession/nowhook.py`: the Stop hook in the launch settings of sessions started before the move) |
| `bin/openlist.py` | `bin/thread/` | the threads, the rest |
| `bin/oneturn.py` | `bin/thread/` | the threads, the rest |
| `bin/ownerclash.py` | `bin/tickets/` | the ticket state machine, step 1: its owner rules |
| `bin/owners.py` | `bin/myprs/` | My PRs, the rest |
| `bin/passapproval.py` | `bin/reviews/` | reviews, the rest |
| `bin/passfolder.py` | `bin/reviews/` | reviews, the rest |
| `bin/passfound.py` | `bin/myprs/` | wave 2 (My PRs) |
| `bin/passnotes.py` | `bin/reviews/` | reviews, the rest |
| `bin/passstop.py` | `bin/reviews/` | reviews, the rest |
| `bin/pausedstart.py` | `bin/netpause/` | the network pause, the rest |
| `bin/pausepass.py` | `bin/reviews/` | reviews, the rest |
| `bin/phonectl.py` | the host | none: it stays |
| `bin/planlimit.py` | `bin/reviews/` | reviews, the rest |
| `bin/postreplies.py` | `bin/fixpush/` | Auto-push, the rest |
| `bin/pr-watchd.py` | the host | wave 3 (the watcher) |
| `bin/prbatch.py` | `bin/cards/` | cards, the rest |
| `bin/preparing.py` | `bin/reviews/` | reviews, the rest |
| `bin/promptwait.py` | `bin/devsession/` | the dev session |
| `bin/prswitches.py` | `bin/myprs/` | My PRs, the rest |
| `bin/prwatch.py` | the host | every move-out takes its part |
| `bin/pullnote.py` | `bin/fixpush/` | Auto-push, the rest |
| `bin/pushfixes.py` | `bin/fixpush/` | Auto-push, the rest; its PushTop and FixTop stay at the top |
| `bin/pushready.py` | `bin/fixpush/` | Auto-push, the rest |
| `bin/pushseen.py` | `bin/fixpush/` | Auto-push, the rest |
| `bin/queueplace.py` | `bin/reviews/` | reviews, the rest |
| `bin/queuetop.py` | the host | none: it stays |
| `bin/readsnow.py` | `bin/reviews/` | reviews into a plugin, part 2: its old names, until their callers move |
| `bin/reapply.py` | the host | none: it stays |
| `bin/rebasenow.py` | the host | none: it stays |
| `bin/rebasetell.py` | `bin/devsession/` | the dev session |
| `bin/refs.py` | the host | none: it stays |
| `bin/refusals.py` | `bin/guard/` | the guard, the rest |
| `bin/reporead.py` | the host | wave 3 (the watcher) |
| `bin/reporttell.py` | `bin/devsession/` | the dev session |
| `bin/resolvedby.py` | `bin/reviews/` | reviews, the rest |
| `bin/review-plan.py` | the host | none: its command line stays (review sessions run it by its path; the work is `bin/reviews/lockqa.py`) |
| `bin/review-status.py` | `bin/reviews/` | reviews into a plugin, part 2 |
| `bin/reviewowes.py` | `bin/thread/` | the threads, the rest |
| `bin/reviewsave.py` | `bin/reviews/` | reviews, the rest |
| `bin/reviewstop.py` | the host | none: it stays |
| `bin/reviewtools.py` | `bin/guard/` | the guard, the rest |
| `bin/rogue.py` | `bin/reviews/` | reviews into a plugin, part 2: its old names, until their callers move |
| `bin/selfmark.py` | `bin/myprs/` | My PRs, the rest |
| `bin/selfnews.py` | `bin/myprs/` | My PRs, the rest |
| `bin/selfrecheck.py` | `bin/myprs/` | wave 2 (My PRs) |
| `bin/selfrefs.py` | `bin/myprs/` | My PRs, the rest |
| `bin/selfreview.py` | `bin/myprs/` | wave 2 (My PRs); its MINE_TOP (myprs' Top) stays at the top |
| `bin/selfstart.py` | `bin/myprs/` | wave 2 (My PRs) |
| `bin/selfticket.py` | `bin/myprs/` | My PRs, the rest |
| `bin/selftools.py` | `bin/myprs/` | wave 2 (My PRs) |
| `bin/sessionend.py` | `bin/reviews/` | reviews into a plugin, part 2: its old names, until their callers move |
| `bin/sendreport.py` | `bin/tickets/` | tickets, the rest |
| `bin/sessiongrants.py` | `bin/devsession/` | the dev session |
| `bin/sessionguard.py` | the host | none: it stays |
| `bin/sessionjob.py` | `bin/reviews/` | reviews, the rest |
| `bin/sessionlive.py` | `bin/devsession/` | the dev session |
| `bin/settlefinding.py` | `bin/settle/` | settle, the rest |
| `bin/setup.py` | the host | none: it stays |
| `bin/shortpass.py` | the host | its failing-check kind with failing checks, the rest; its old names with reviews into a plugin, part 2 |
| `bin/shorttop.py` | the host | none: it stays |
| `bin/skillclash.py` | `bin/skills/` | skills, the rest |
| `bin/skillsync.py` | `bin/skills/` | skills, the rest |
| `bin/skilltaken.py` | `bin/skills/` | skills, the rest |
| `bin/skilltalk.py` | `bin/skills/` | skills, the rest |
| `bin/solveconflict.py` | `bin/conflictsession/` | conflict sessions, the rest |
| `bin/stackhand.py` | `bin/handed/` | handed changes, the rest |
| `bin/startfail.py` | `bin/reviews/` | reviews, the rest |
| `bin/startsoon.py` | `bin/reviews/` | reviews into a plugin, part 2: its old names, until their callers move |
| `bin/statesctl.py` | the host | none: it stays |
| `bin/stepsrun.py` | the host | none: the watcher's own wiring of the check's steps (`bin/checksteps/`) |
| `bin/stoppedlock.py` | `bin/reviews/` | reviews, the rest |
| `bin/storyfooter.py` | `bin/tickets/` | tickets, the rest |
| `bin/storystatus.py` | `bin/tickets/` | tickets, the rest |
| `bin/storywake.py` | `bin/tickets/` | tickets, the rest |
| `bin/takeover.py` | `bin/devsession/` | the dev session |
| `bin/teamcarry.py` | `bin/teamcomments/` | team comments, the rest |
| `bin/tellcard.py` | `bin/devsession/` | the dev session |
| `bin/threadcarry.py` | `bin/thread/` | the threads, the rest |
| `bin/threadhint.py` | `bin/thread/` | the threads, the rest |
| `bin/threadread.py` | `bin/thread/` | the threads, the rest |
| `bin/threadreply.py` | `bin/thread/` | the threads, the rest |
| `bin/threadreview.py` | `bin/thread/` | the threads, the rest |
| `bin/threadsays.py` | `bin/thread/` | the threads, the rest |
| `bin/threadsender.py` | `bin/thread/` | the threads, the rest |
| `bin/ticketchatmirror.py` | the host | none: it stays (puts what a ticket's session says in its chat: `bin/ticketchat/`) |
| `bin/ticketcheckouts.py` | `bin/tickets/` | tickets, the rest |
| `bin/ticketctl.py` | `bin/tickets/` | tickets, the rest |
| `bin/ticketdraftctl.py` | the host | none: it stays (the top of `bin/newticket/`'s commands) |
| `bin/ticketfacts.py` | `bin/tickets/` | tickets, the rest |
| `bin/ticketgoon.py` | `bin/tickets/` | tickets, the rest |
| `bin/ticketmine.py` | `bin/tickets/` | tickets, the rest |
| `bin/ticketread.py` | `bin/tickets/` | tickets, the rest |
| `bin/ticketsession.py` | `bin/devsession/` | the dev session |
| `bin/ticketstart.py` | `bin/tickets/` | tickets, the rest |
| `bin/update.py` | the host | none: it stays |
| `bin/updaterestart.py` | the host | none: it stays |
| `bin/updatestep.py` | `bin/updates/` | wave 3 (the watcher) |
| `bin/updatetop.py` | the host | none: it stays |
| `bin/waitmark.py` | `bin/waits/` | waits, the rest |
| `bin/watch-prs.py` | the host | wave 3 (the watcher) |
| `dashboard/approvepress.py` | `bin/reviews/` | reviews, the rest |
| `dashboard/chatroutes.py` | the host | none: it stays (wires `bin/chat/`'s addresses) |
| `dashboard/checkrerun.py` | `bin/failingchecks/` | failing checks, the rest |
| `dashboard/configundo.py` | `bin/settings/` | settings, the rest |
| `dashboard/fontfiles.py` | the host | none: it stays |
| `dashboard/looks.py` | the host | none: it stays |
| `dashboard/mine.py` | `bin/myprs/` | wave 2 (My PRs) |
| `dashboard/minethread.py` | `bin/thread/` | the threads, the rest |
| `dashboard/mytickets.py` | `bin/tickets/` | tickets, the rest |
| `dashboard/newcode.py` | the host | none: it stays |
| `dashboard/newticketroutes.py` | the host | none: it stays (wires `bin/newticket/`'s addresses) |
| `dashboard/pages.py` | the host | none: it stays |
| `dashboard/reviewpress.py` | `bin/reviews/` | reviews, the rest |
| `dashboard/server.py` | the host | wave 3 (the server's routes) |
| `dashboard/sessionsheet.py` | `bin/activity/` | Activity, Logs and Sessions |
| `dashboard/settingsread.py` | `bin/settings/` | settings, the rest |
| `dashboard/stream.py` | the host | none: it stays |
| `dashboard/support.py` | the host | none: it stays |
| `dashboard/termsession.py` | `bin/terminal/` | the terminal |
| `dashboard/threadcard.py` | `bin/thread/` | the threads, the rest |
| `dashboard/ticketchatroutes.py` | the host | none: it stays (wires `bin/ticketchat/`'s address) |
| `dashboard/watched.py` | the host | none: it stays |
| `dashboard/workerask.py` | `bin/reviews/` | reviews, the rest |

### The move-outs left to do

The move of 2026-10-23 took in, in one go, every loose file whose imports let it: into `bin/activity/`, `bin/cards/`,
`bin/devsession/`, `bin/skills/` and `bin/terminal/` (new) and into `bin/failingchecks/`, `bin/guard/`, `bin/myprs/`,
`bin/reviews/`, `bin/settings/`, `bin/thread/` and `bin/tickets/`. A script moved them with git and rewrote every
import and path; each plugin's `api.py` names them (`bin/core/moved.py`) until it narrows to the few names they give.
The rows above are the files left, each for one of two reasons:

- it takes what only the app's host has from `bin/prwatch.py` (`report`, `recovered`, `load`, `HOST`) or a function of
  prwatch's own: its move-out passes the host in (a function that needs it takes it first), or first moves that
  function into core or its plugin (as `session_repo`, `describe` and `stale_main_of` went to core, `working_hours` to
  settings);
- it imports a module bound for another plugin that imports its own plugin back (the knot below): its move-out turns
  one of the two imports into a hook point.

Core imports only core. Where a file bound for core read a plugin (`messenger.py` read `bin/health/`'s session
list), its move-out passes that in as an argument, as `core/caller.py` and `core/messenger.py` take it.

A knot to untie: My PRs' private review, the threads, the dev session and Auto-push import each other today
(`selfreview.py` → `threadsays.py` → `pushfixes.py` → `takeover.py` → `selfreview.py`). Tickets and the dev session
too: `ticketfacts.py` reads the sessions, `ticketsession.py` reads the tickets' stories. As plugins they may not. Each
move-out turns such an import into a hook point the other plugin fills; `tests/test_layers.py` fails a circle left.

### The parked move-outs

The 26 parked move-outs (`dev/queue/parked/app/`, names starting "move-out-") take parts out of the big files. On 2026-10-13 none
went back in the queue: each is built, or a queued item covers it. They stay parked.

- Built: 79 the clock (`bin/core/clock.py`), 88 gh (`bin/core/github.py`), 89 errors (`bin/errors/`).
- Reviews into a plugin, part 2: 82 a closed session opened again, 94 the queue, 95 one session and tmux.
- Wave 2: 91 what each card says (cards).
- Wave 3, the watcher: 80 health, 90 the watcher's schedule.
- Wave 3, the server's routes: 81 the setup wizard, 92 team presets, 93 Settings' save and undo.
- Wave 3, the pages: 70 to 78 and 83 to 87, the page's parts as components.
