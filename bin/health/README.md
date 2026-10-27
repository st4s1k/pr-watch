# health

Can this Mac reach GitHub and Claude, is Claude Code logged in, and which Claude Code sessions run on this Mac. Five
modules, one job each: `probe.py` (the health check), `login.py` (Claude Code's login check), `sessionlist.py` (Claude
Code's own session list; whether a session's process runs is `core/alive.py`), `running.py` (does the session a kept "started" record names run), `stepfail.py` (the lines of a failing step). DECISIONS.md: "No network is a pause, not
errors", "Claude Code is logged out only when it says so".

## What it takes

- From the host (`core/host.py`): `github` for who gh is logged in as on each host, and what `report(...)` needs for
  the network pause's record (through the netpause api).
- From the sessions feature's api: `read`, `ours` (the name table: a session's job, and whether PR Watch started it).
- From core: `core.clock` (stamps), `core.files` (the kept login answer, written whole), `core.log` (one line),
  `core.commands` (ps, for when a session's process started).
- From the netpause feature's api: `offline` (a probe that got no answer) and `pause_for_claude` (Claude's servers do
  not answer either).
- From the environment: `PR_WATCH_CLAUDE_URL` (the tests': never the real servers), else `ANTHROPIC_BASE_URL`, else
  Claude's servers; `PR_WATCH_PROBE_TIMEOUT` (10 s), `PR_WATCH_LOGIN_SECONDS` (30 s), `CLAUDE_CONFIG_DIR`.

## What it gives

It hooks no point: the top calls its api. Each name is typed.

| Name | What it gives | Who calls it |
|---|---|---|
| `failing(host, config, waiting)` | what does not answer: `["GitHub"]`, `["Claude"]`, both, or `[]` (green) | `bin/pausedstart.py` |
| `live(record)` | does the session a kept "started" record (a fix session's start, a chat) names run: `True`, `False`, or `None` (unknown); a young record is unknown, not dead | the readers of `devstarts.json` and the chat records |
| `PROBE_SECONDS` | the longest a probe waits | `bin/pr-watchd.py` (each check's first call) |
| `ready(host, config, claude, now)` | the login check before a background start, a good answer kept 10 min; logged out while Claude's servers do not answer is the pause | `bin/background.py`, `bin/devhands.py` |
| `failure_line(failing, previous, key, text, at)` | the actions.log line for a step that fails (again at most every 30 min), and its record in `failing` | `bin/pr-watchd.py` |
| `recovery_lines(previous, failing, ran_ok)`, `reached_hosts(repos, ran_ok, failing)` | a line for each step that works again, and the hosts a check reached | `bin/pr-watchd.py` |
| `setup_line(claude, version)` | the setup page's Claude Code line | `bin/setup.py` |
| `sessions(folder)` | the Claude Code sessions that run now (none exiting or a zombie), one row per session id, with what each waits on in its window and what tells it from another of its name | `bin/devsession/devsession.py`, `bin/answers.py` and the other commands that give it to `core/caller.py`, `bin/promptwait.py`, the My PRs cards, … |
| `once(found)` | a function that gives `sessions()`, read at its first call only (or `found`) | `bin/threadcarry.py`, `bin/answerclock.py`, `bin/needsyou.py`, the My PRs cards |
| `label(one, unnamed)` | a session's name as every list and line says it: beside another live session of that name, its folder's last part too (and when it opened, in the same folder) | `bin/tellcard.py`, `bin/devsession/devsession.py`, `bin/promptwait.py`, `bin/ticketfacts.py`, the My PRs cards |
| `files_of`, `newest`, `of_pid`, `messaging`, `named` | one session's files, its newest process, the session a process runs, whether it takes messages, its name | `bin/answers.py` and the other commands that give it to `core/caller.py`, `bin/reviews/messages.py` (for `core/messenger.py`), `bin/errorsctl.py`, … |
| `transcript(session)`, `claude_dir()` | the log Claude Code keeps of a session, and its config folder | the cards' hover, the model list, refused steps, … |

## The files it owns

- `<state_dir>/background/claude-login.json`: `{"at"}`, the last good login check, believed 10 min.

It reads Claude Code's own files and never writes them: `~/.claude/sessions/<pid>.json` (the session list) and
`<config folder>/projects/*/<session id>.jsonl` (a session's log).

## Its tests

`tests/` in this folder, on the test kit or with temporary folders: seconds, no install, no Chrome. `test_api.py`
checks the contract: the names above, each typed, and pyright finds no fault in the modules (`tests/typecheck.py`,
on this Mac only). The top's parts (the watcher's start while paused): `tests/test_netpause_top.py`.
