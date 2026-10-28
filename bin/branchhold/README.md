# branchhold

One job holds a PR's branch at a time, in this order: conflict, rebase, fixes, check, push. A job takes the branch before
it works and gives it back after; one that finds it held waits and tries again at its next turn (the card says "waits: the
fixes job holds the branch"). For a free branch, a job earlier in the order that asked in the last 10 minutes goes
before a later one; the job that holds it keeps it. A hold lapses after 60 minutes, read from its stamp: a session that ended holds nothing for ever.

## What it takes

- From core: `core.files` (written whole, one writer at a time), `core.clock` (stamps). From the thread feature's api:
  `key_of` (one key per PR).
- Nothing from the host: it hooks nothing. The jobs call it: Auto-rebase (`bin/rebase/auto.py`), the fix session's message
  (`bin/threadcarry.py`, given back by `fixes-staged`) and the push (`bin/apppush/`).

## What it gives

| Name | What it does |
|---|---|
| `take`, `give` | the branch taken ("" when it is the job's, else the job that goes first), and given back by its holder |
| `holder` | the job that holds the PR's branch now |
| `drop` | a merged or closed PR's hold gone |
| `ORDER`, `LIMIT`, `ASKED` | the jobs in order, the minutes a hold lasts, the minutes an earlier job's ask counts |

## The file it owns

`<state_dir>/branchhold.json` (and its `.lock`): `{"<repo>#<PR>": {"job", "at", "asked": {"<job>": "<stamp>"}}}`.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `record.py` | branchhold.json: who holds, who asked |
