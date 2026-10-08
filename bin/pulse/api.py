"""The pulse feature: a log of what moved, written at each check of the watcher to <state_dir>/pulse.log (new PRs,
pushes, reviews, approvals, merges, closed PRs, checks gone red or green again; yours too; main's own CI gone red or
green again), kept 14 days, for the pulse page (README.md beside it: what it takes, what it gives, the files it
owns). Nothing on the page shows it yet.
register(host) plugs it in; the cards' read keeps verdicts() with each PR; the page will read summary()."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from pulse import logfile, record, reviews  # noqa: E402

LOG, FOLDER = logfile.NAME, record.FOLDER
verdicts = reviews.verdicts                            # (a PR's reviews, its author) -> {login: {kind: {commit, at}}}
summary = logfile.summary                              # (state_dir, since, now) -> {"counts", "today"}


def register(host):
    """Writes what moved after each check of the watcher (check)."""
    host.on("check", lambda config, state_dir, at: record.after_check(host, config, state_dir, at))
