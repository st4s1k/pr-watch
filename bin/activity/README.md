# activity

Activity, Logs and Sessions: the sheets of what PR Watch did. It hooks nothing: the top uses its modules.

- `modelweek.py`: Activity's numbers of the week: one line per kind of session and its model.
- `sessionlog.py`: Export on a review session's terminal: its Claude Code log as one Markdown file.
- `logread.py`: the logs the Logs sheet follows: events.log and errors-history.log, a line each; the archived days
  come in front of today's through `bin/logs/` (`read_past`).

The top reaches a module by its name through `api.py` (`from activity.api import modelweek`; `bin/core/moved.py`) until
the api narrows to the few names they give.

`dashboard/sessionsheet.py` follows when what it takes of the top comes in through the host.
