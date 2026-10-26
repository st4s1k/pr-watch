# oldstate

PR Watch's state folder lives in `~/.pr-watch`. A folder from before the move (`<tickets_dir>/.pr-watch`,
`~/Library/Application Support/PR Watch/state`, or the `state_dir` of an old `config.json`) is named in the Errors
panel under "state folder" until it is gone:

- Something still uses it: `<folder> is PR Watch's old folder, still used by Docker Desktop (47110, 47295). Quit and
  reopen these.` (a warning)
- Nothing uses it: `<folder> is PR Watch's old folder and nothing uses it.`, with the line that removes it as the fix
  hint: `rm -rf '<folder>'` (info).
- The folder is gone: the record works again.

Looked at most every 15 minutes: `lsof` and `ps` are one second each.

## What it takes

- From core: `core.movehome` (`old_states`), `core.commands` (`outside`: lsof and ps), `core.files`, `core.clock`,
  `core.log` (`one_line`).
- From the host: `check` (after each check of the watcher) and `report` / `recovered` (the Errors panel).

## What it gives

It hooks one point, `check`. Each name is typed.

| Name | What it does | Who calls it |
|---|---|---|
| `register(host)` | hooks `check` | `bin/prwatch.py` (`FEATURES`) |
| `FILE` | its file's name in the state folder | its tests |

## The files it owns

- `<state_dir>/oldstate.json`: `{"at": the last look, "folders": the old folders named then}`, written at each look.

## Its parts

| File | Job |
|---|---|
| `api.py` | the check's turn: which old folders are there, their records; `register` |
| `users.py` | what uses a folder: `lsof +D` and the environments `ps -E` shows |

## Its tests

`tests/` in this folder, seconds: `test_oldstate.py` on the test kit with lsof and ps answered in the test and
temporary folders; `test_api.py`: the contract, each name typed.

## Not covered

`docker desktop start` run from a session may open the app without `open`: it then keeps the session's environment.
A session's `open` (the stand-in in `<state_dir>/docker-bin`) hands your Docker config to what it opens
(`bin/core/dockerenv.py`).
