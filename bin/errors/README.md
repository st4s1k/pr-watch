# errors

One record per distinct failure in `<state_dir>/errors.log`, announced when it matters, shown in the dashboard's
Errors panel. The first feature built as a plugin (ARCHITECTURE.md): the pattern the others follow.

## What it takes

- From the host (`core/host.py`): `clock()` for the time of a record, `config()` for the state folder and
  `errors.still_failing_minutes`, `notify(...)` for an announcement (the host keeps the rule: nothing while shut
  down, only a critical one with Notifications off or outside the working hours).
- From core: `core.clock` (stamps, "yesterday 14:41"), `core.log.one_line`, `core.github.failure_kind` (gh logged
  out or GitHub down on many repos is one notification).

## What it gives

| Hook point | What it does |
|---|---|
| `errors` | `host.report(...)` writes or counts up a record, `host.recovered(...)` marks one working again |
| `check` | after each check of the watcher: "works again" for an announced error that stayed fixed 10 min |
| `routes` | `GET /api/errors`, `POST /api/errors/acknowledge` (the Errors panel) |
| `settings` | config.json's `errors` block: `still_failing_minutes` (30) |

`api.py` also gives what other parts read: `read_errors`, `errors_summary`, `error_text`, `resolved`,
`errors_path`, `history_path`, `HISTORY_FILE`, `HISTORY_FIELDS`, `error_key`, `redact`, `notices` (the dashboard's
toasts), `notice_text`; and on the host it was registered with: `acknowledge`, `announce_recovered` (the dashboard's
health check), `scripts_back` (the watcher's start), `recovered_if` (the network pause: the records the drop
left). prwatch.py binds those to its host, so `prwatch.report(...)` and the rest work as before.

## The files it owns

- `<state_dir>/errors.log`: JSON lines, oldest first, readable by this user only; `errors.log.1` the older records
  past 256 KB; `errors.log.lock` its lock (the watcher and the dashboard write it side by side).
- `<state_dir>/errors-history.log`: every occurrence, one JSON line each (time, id, source, severity, repo, message,
  detail), appended under errors.log's lock and never rewritten; `errors-history.log.1` the one older file past 5 MB.
  The dashboard's Logs sheet shows it (its Errors tab, through `GET /api/logs?name=errors`).
- `<state_dir>/.scripts-gone`: written by the LaunchAgent's guard when the scripts are gone; removed at the next start.

## Its parts

| File | Job |
|---|---|
| `api.py` | `register(host)`, and the names others may use |
| `records.py` | errors.log: keys, secrets blanked out, read and written whole under its lock, a record as text |
| `announcing.py` | the rules of when an error is announced (pure) |
| `history.py` | errors-history.log: each occurrence appended, the file moved aside past 5 MB |
| `model.py` | `report`, `recovered`, announcements, acknowledge: on the host |
| `routes.py` | the Errors panel's addresses |
| `tests/` | its tests on the test kit (`tests/kit.py`): seconds, no install, no dashboard |

The terminal's commands stay at the top: `bin/errorsctl.py` (pr-watch-ctl.sh errors, errors-ack, report). Its older tests,
which start the dashboard and the watcher, stay in `tests/test_errors.py`.
