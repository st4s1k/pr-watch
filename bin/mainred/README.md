# mainred

One notification when a repo's main goes red, and one when it is green again. On the dashboard, the dot before each
repo on the Repos list shows the same state (`dashboard/ui/cidot/`); this feature only tells the turns.

- `trading: main went red`, then the failing check and when: `build (ubuntu-latest) failed on main at 14:02`. A click
  opens the check's page.
- `trading: main is green again`, then how long it was red: `red for 38 min`. A click opens main's commits.

Only a settled state counts, red or green, and the last one stays until another settles. So none comes while checks
run, for main with no checks, for a read that failed, or for a run again that fails again. Main's first sight tells
nothing: a repo just added, or the first check after an update. The two share a group per repo: green again takes the
place of its red.

## What it takes

- From core: `core.files` (written whole), `core.clock` (`when`, `span`), `core.log` (`one_line`).
- From the host: `check` (after each check of the watcher) and `report` / `recovered` (the Errors panel).
- From the host: `notify`, by the rule every part keeps (the Notifications switch, the working hours).
- The cards the check wrote, `<state_dir>/dashboard-cards.json` (`bin/cardread.py`): each repo's `mainCi`.
- `mainCi` is main's own CI as `bin/mainci.py` reads it: green, red, running, none or unknown, the failing checks, since
  when.

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `check` |
| `FILE` | its file's name in the state folder |

## The files it owns

- `<state_dir>/main-ci.json`: `{"<repo>": {"settled": "red", "green" or none, "redSince": when main went red, else
  none}}`, written whole at each check before the notifications: a turn is never told twice, after a restart neither.
  A repo whose read failed keeps its entry.

## Its parts

| File | Job |
|---|---|
| `api.py` | the check's turn: the cards and `main-ci.json` compared, the notifications sent; `register` |
| `turns.py` | one repo's turn, and the words of its notification |
