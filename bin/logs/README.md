# logs

Each log of the state folder holds only today. Once a day, at the first check, every log moves to
`archive/<name>-YYYY-MM-DD.log.gz` (the day before), and the archives older than `keep_logs_days` (default 7, 1 to 90)
go. A line written while a log moves lands in the new file, once. Read an old day with `zless`.

## What it takes

- From core: `core.files` (`held`, one mover at a time), `core.log` (`append`, which follows a log that was moved).
- From the host: `check.start` (the first check of the day starts the move, before it writes a line), `clock`.
- `keep_logs_days` is a key of config.json of its own (`DEFAULTS` and `FIELDS` of bin/settings/), not a block.

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `check.start` |
| `due(state_dir, today, keep_days)` | the day's move and clean-up, once a day; never raises |
| `read_past(state_dir, name, days, today)` | a log's archived lines of the last `days` days, oldest first |
| `read_days(state_dir, name, days, today)` | a log's lines of the last `days` days, then today's, oldest first |
| `ARCHIVE`, `KEEP_DAYS` | the folder's name; the days an archive stays when the setting is not there |

## The files it owns

- `<state_dir>/archive/<name>-<day>.log.gz`: one per log per day (a second move the same day adds a gzip member).
- `<state_dir>/archive/.rotated`: the day of the last move. `.rotate.lock`: held while it moves.
- Not moved: `errors.log`. It holds the Errors panel's open records, not a log of days; the tracker caps it itself.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, `register` |
| `rotate.py` | the move, the clean-up, the read back |
