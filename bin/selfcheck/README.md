# selfcheck

PR Watch answers "am I healthy?" itself: green, or one line per problem with its time, its owner and the rule that
found it. `pr-watch-ctl.sh health [--json]` prints it (exit 0 green, 1 not) and `GET /api/health` carries it as
`green` and `problems`, beside the `checks` lines of the Errors panel's Health section. Two modules, one job each:
`rules.py` (the app's own facts) and `flow.py` (the flow rules, from the move log and the tables). DECISIONS.md: "No
network is a pause, not errors".

## What it takes

Nothing from the host: every rule is a function of the facts it is given (the time too), so a test passes a made-up
case. The top (`bin/healthctl.py`) reads the facts: `setup.health()`'s lines, `health.json`, `errors.log`,
`rogue.json` (through the reviews api), `session-now.json` and the running sessions (through the devsession and health
apis), `state-machine.log` and the tables (`bin/statesctl.py`), the card list, the merged list and the kept states.
From core: `core.clock` (stamps).

## What it gives

It hooks no point. Each name is typed; a problem is `{"rule", "what", "since", "detail", "owner", "line"}`, its line
`<what>[ since HH:MM UTC][: <detail>] · <owner> · <rule>`.

| Name | What it gives |
|---|---|
| `checks(lines)` | a red health line but a repo's: the watcher, a login (owner "you"), the state folder, the config |
| `steps(health)` | a step health.json keeps as failing; none while paused for the network |
| `errors(records, now, apart)` | an error open over an hour and seen in the last 30 min, acknowledged or not |
| `rogue(count, seen, record, at)` | each rogue session the last look saw, once it has seen one twice |
| `waits(lines, live, now)` | a live session that waits on PR Watch for over 30 min |
| `moves(lines)`, `late`, `missed`, `truth` (`pr_sides`, `ticket_sides`) | the flow rules: a key past its state's limit, an expected step that did not come, a state GitHub or Jira contradicts |
| `verdict(problems, at)`, `text(verdict)` | the answer and its words ("PR Watch: green", or the lines) |

The flow rules are the dev side's flow watch (`dev/runner/ts/flow.ts`, `flowtruth.ts`) by wall time: the app keeps no
note of the Mac's sleep, so a key can look late after a sleep. A kept state under 10 min old is not checked against
GitHub or Jira (the dev watch's second look).

## The files it owns

None. It reads and never writes.

## Its tests

`tests/` in this folder: seconds, pure. The top: `tests/test_healthctl.py`.
