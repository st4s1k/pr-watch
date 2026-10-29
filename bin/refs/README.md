# refs

The reference repos: the local git folders a review reads for decisions and contracts (config `reference_repos`,
e.g. an architecture repo or a shared library). They are read at their latest main: fetched first, then read from
`origin/<default branch>` at the commit that fetch recorded, never from the folder's own files. A fetch moves only
`origin/<default branch>`: the person may have their own work in those folders. Settings lists them with their
last fetch and has Fetch now. Moved in from the top (the item "Move-out: the reference repos").

## What it takes

- From core: `core.git` (git in the folders, the calls to origin), `core.clock` (`STAMP`, `parse_stamp`, `span`),
  `core.files` (`locked`, `read_json`, `write_json`), `core.host` (its type).
- From the host: `clock` (the time a fetch is recorded at, and how old it is) and `report` / `recovered` (a failed
  fetch in the Errors panel, and when it works again).
- From the dashboard, as an argument of `register`: its settings now (`dashboard/server.py`'s `settings_now`).
- From the command line, as arguments of `run_ctl`: the app's host and its config's read (`bin/refs.py`).
- From the environment: `PR_WATCH_LOCAL_REMOTES_ONLY` (fetch only from a local folder: the test sandbox) and
  `PR_WATCH_FETCH_TIMEOUT` (core/git.py).

## What it gives

It hooks one point, `routes`: `GET /api/refs` (the repos as the last fetch left them) and `POST /api/refs/fetch`
(Fetch now: `{ok, message, repos}`, 500 when one failed). Each name is typed.

| Name | What it does | Who calls it |
|---|---|---|
| `register(host, settings)` | hooks Settings' addresses; `settings()` is config.json as the dashboard has it now | `dashboard/server.py` |
| `run_ctl(host, load, args)` | the command line: `sync`, `status`, `ls`, `show`, `grep`, `diff <repo> <from> [-- <path>...]` (what changed in those paths since a commit), `permalink` (`refs.py` with no arguments prints them) | `bin/refs.py` |
| `default_branch(path, recorded=None)` | origin's default branch as a folder has it: the last sync's, else origin/HEAD's, else main, else master | `bin/passfolder.py` (where a pass's folder starts when its PR's head cannot be fetched) |
| `sync(host, config)`, `status(config)` | the fetch of every repo, and what the last one recorded (no network) | `bin/selfrefs.py` |
| `changed(config, name, since, paths)` | of `paths`, those the commit read changed since the commit `since`; all of them when the folder lacks `since` (a force-push) | `bin/selfrefs.py` |
| `reads_of(config, session)`, `forget_reads(config, session)` | the files a review's session read (`{repo: {path: commit}}`), and dropping them | `bin/selfreview.py`, `bin/selfstart.py` |
| `fetch_one(host, path, name, before)` | one folder fetched, its new record; moves only origin's main | `bin/chatreads/code.py` (a repo that is not a reference repo) |

`bin/refs.py` stays the command's path: review sessions, the skills (`check-reference`'s `refs.sh`, pr-review,
pr-fix, pr-implement) and their permission rules name it.

## The files it owns

`<state_dir>/refs.json`: per folder, what the last syncs recorded: its name, the default branch, the commit read,
the last good fetch and the last failure. `refs.json.lock`: one sync at a time (a review pass and Fetch now wait
for each other). `<state_dir>/refs-reads/<session>.json`: what a review's session (`PR_WATCH_BACKGROUND`) read with `show` and `grep`:
`{repo name: {path: the commit it was first read at}}`, kept by its self-end in the review's record
(`bin/myprs/refschange.py`). `reference_repos` in config.json is Settings'.

## Its parts

| File | Job |
|---|---|
| `api.py` | what it gives |
| `refs.py` | which repos, what the last syncs recorded, and their fetch |
| `reads.py` | what a pass reads at the commit read: a file, a folder's names, a git grep, a diff since a commit, a web link; and which files a review's session read |
| `ctl.py` | the command line |
| `routes.py` | Settings' addresses |

## Its tests

`tests/` in this folder, seconds: no install, no dashboard, no Chrome. `test_routes.py`: Settings' list and Fetch
now through the routes point, on the test kit, against a local bare remote: the time a fetch is recorded at is the
host's, a failed fetch is told to the host and so is its recovery, a Fetch now that breaks says so.
`test_reads.py`: the web link from every form of origin's URL. `test_api.py`: the contract, the names above, each
typed, and pyright finds no fault in the modules (`tests/typecheck.py`, on this Mac only). The top keeps
`tests/test_refs.py`: the command line in a sandbox, the person's work left alone, the reads at the commit read and
the dashboard's addresses.
