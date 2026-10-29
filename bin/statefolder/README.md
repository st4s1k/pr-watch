# statefolder

One table of every path PR Watch writes in its state folder (`~/.pr-watch`): the code that writes it (its owner) and
how long it stays (its lifetime). A sandbox test that leaves a path the table does not list fails and names it.

## What it takes

Nothing: `table.py` is data and two small functions (`os`, `fnmatch`).

## What it gives

| Name | What it does |
|---|---|
| `TABLE` | `[(pattern, owner, lifetime)]`; a pattern is relative to the state folder, "/" between folders, `fnmatch` per segment |
| `LIFETIMES` | each lifetime with its plain line: `log`, `archive`, `capped`, `pr`, `mark`, `kept`, `session`, `update`, `unbounded` |
| `unlisted(state_dir)` | the files under a state folder no pattern covers, sorted |

`unbounded` is a known leak: it names a path with no end yet. The lines only go (a fix gives the path a real end);
a test refuses a new one.

## The files it owns

None: it writes nothing.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use |
| `table.py` | the table, the lifetimes, `covered`, `unlisted` |
