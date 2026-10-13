# mainred

Main's own CI in each repo, and one notification when a repo's main goes red, and one when it is green again. The
cards' read reads main's CI through this feature at each check and keeps it with the repo's cards; on the dashboard,
the dot before each repo on the Repos list shows it (`dashboard/ui/cidot/`). Main's CI moved in from the top (the item
"Move-out: main's red dot, the rest").

- `trading: main went red`, then the failing check and when: `build (ubuntu-latest) failed on main at 14:02`. A click
  opens the check's page.
- `trading: main is green again`, then how long it was red: `red for 38 min`. A click opens main's commits.

Only a settled state counts, red or green, and the last one stays until another settles. So none comes while checks
run, for main with no checks, for a read that failed, or for a run again that fails again. Main's first sight tells
nothing: a repo just added, or the first check after an update. The two share a group per repo: green again takes the
place of its red.

## What it takes

- From core: `core.files` (written whole), `core.clock` (`when`, `span`, `failing_since`), `core.log` (`one_line`),
  `core.checkstate` (a check's state in one word, and the repos' own Stale main check, left out).
- From the host: `check` (after each check of the watcher) and `report` / `recovered` (the Errors panel).
- From the host: `notify`, by the rule every part keeps (the Notifications switch, the working hours).
- From the cards' read, as an argument of `main_ci`: its GitHub reader (`gh`), which goes with the ETag of the last
  answer (`core.ghreads`): an unchanged main costs no rate.
- The cards the check wrote, `<state_dir>/dashboard-cards.json` (`bin/cardread.py`): each repo's `mainCi`, as
  `main_ci` gave it.

## What it gives

It hooks one point, `check`. Each name is typed.

| Name | What it does | Who calls it |
|---|---|---|
| `main_ci(repo, branch, before, now, gh)` | main's own CI now: one read of the check runs on `branch`'s newest commit; a read that fails keeps `before` and says so; never raises | `bin/cardread.py` |
| `register(host)` | hooks `check` | `bin/prwatch.py` (`FEATURES`) |
| `FILE` | its file's name in the state folder | its tests |

`main_ci` gives `{"state", "sha", "commit", "failing", "running", "redSince", "readAt", "error"}`, and `failedAt` while
its reads fail. `state`: green, red, running, none (no check runs) or unknown (never read well). `failing`: the failed
checks, each with its page, the earliest first. `redSince`: when main went red, kept across checks until it is green.

## The files it owns

- `<state_dir>/main-ci.json`: `{"<repo>": {"settled": "red", "green" or none, "redSince": when main went red, else
  none}}`, written whole at each check before the notifications: a turn is never told twice, after a restart neither.
  A repo whose read failed keeps its entry.

## Its parts

| File | Job |
|---|---|
| `api.py` | the check's turn: the cards and `main-ci.json` compared, the notifications sent; `main_ci`, `register` |
| `mainci.py` | main's own CI in one repo: its check runs read, their state, red since when |
| `turns.py` | one repo's turn, and the words of its notification |

## Its tests

`tests/` in this folder, seconds: no install, no dashboard, no Chrome. `test_mainred.py`: the notifications, on the
test kit. `test_mainci.py`: the read, with GitHub answered in the test. `test_api.py`: the contract, the names above,
each typed, and pyright finds no fault in the modules (`tests/typecheck.py`, on this Mac only). The top keeps
`tests/test_mainci.py`: the cards keep main's CI, and the ETag of an unchanged main through the fake gh.
