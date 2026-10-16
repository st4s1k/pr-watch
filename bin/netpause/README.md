# netpause

PR Watch pauses by itself while it can't reach GitHub or Claude, and goes on when the health check is green. One line
says it: "Paused · can't reach GitHub since 12:36". No errors pile up and nothing notifies. DECISIONS.md: "No network
is a pause, not errors".

## What it takes

- From the host (`core/host.py`): `clock()` for the times, `config()` for the state folder, `log(...)` for its two
  lines in actions.log, `report(...)` for Claude's record.
- From core: `core.clock` (stamps, "12:36", the awake clock), `core.files` (its file, locked), `core.github.failure_kind`
  (what means the network).
- From the errors feature's api: `recovered_if`, which closes its records and the failures the drop left.

## What it gives

| Hook point | What it does |
|---|---|
| `errors.held` | the first failure of a check that can't reach a place pauses, and is that place's one record (info), held until the pause is a minute old (the health check writes it then; a shorter pause leaves none); while paused, any other failure whose message means the network is kept out. The update check's failure alone pauses nothing. |

`api.py` also gives what other parts read or call: `on`, `current`, `due` (the watcher's tick), `ended` (when the
last pause ended), `shown` (the pause once it is a minute old: what the header, the panel and the menu-bar icon
show), `page` and `seen_health` (the cards and health.json without the failures of a drop under a minute:
`unseen.py`), `tried` (a health check's result: green ends the pause), `end`, `pause_for_claude` (Claude's servers
do not answer), `offline` and `cut_off` (the words that mean the network, in a failure's message and on a review
session's screen), `text` and `chip` (the one line), `HINT`, and `counted_from` and `uncounted` (a review's time
limit counts only awake, unpaused time).

The health feature (`bin/health/`) uses `offline` (a probe that got no answer) and `pause_for_claude` (Claude's
servers do not answer either). The top uses it so: `bin/pausedstart.py` (the watcher's start while paused),
`bin/netpasses.py` (a review the drop cut off goes on in its own session), `bin/pr-watchd.py` (a check stops at the
pause), `bin/background.py` (no review starts while paused), `bin/threadcarry.py` (no Auto-fix send),
`bin/updatestep.py` (no update check), `dashboard/server.py` (the chip, the menu-bar summary), `bin/setup.py` (Health's
watcher line).

## The files it owns

- `<state_dir>/paused.json`: while paused `{"since", "triedAt", "sinceAwake", "waitingFor", "groups", "held"}`
  (held: the records waiting for the pause's first minute); between two pauses `{"pausedAwake", "endedAt",
  "lastSince"}`: the awake seconds of every pause so far, and when the last one ended and began.

## Its tests

`tests/test_netpause.py` in this folder, on the test kit: seconds, no install. The top's parts: `tests/test_netpause_top.py`.
