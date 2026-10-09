"""The pulse feature: a log of what moved, written at each check of the watcher to <state_dir>/pulse.log (new PRs,
pushes, reviews, approvals, merges, closed PRs, checks gone red or green again; yours too; main's own CI gone red or
green again), kept 14 days, and the pulse page's words (README.md beside it: what it takes, what it gives, the files
it owns).
register(host) plugs it in, with its address for the dashboard's visits (routes.py); the cards' read keeps verdicts()
with each PR; the status read adds the pulse page's words with with_page()."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from pulse import logfile, pageview, record, reviews, routes, visit  # noqa: E402

LOG, FOLDER, VISIT, LOCAL = logfile.NAME, record.FOLDER, visit.FILE, routes.LOCAL
verdicts = reviews.verdicts                            # (a PR's reviews, its author) -> {login: {kind: {commit, at}}}
summary = logfile.summary                              # (state_dir, since, now) -> {"counts", "today"}
seen = visit.seen                                      # (state_dir, now): the dashboard was looked at on this Mac


def page(config, repos, mine, hours, checked, now):
    """The pulse page's words (pageview.view) for the page's repos and your PRs: since the last visit, or before the
    day's first, the working hours' start (hours: the host's working_hours(), {on, from}). checked: when the last
    check ended."""
    state_dir = config["state_dir"]
    since = visit.since(visit.last(state_dir), hours["from"] if hours.get("on") else None, now)
    me = {repo["name"]: repo.get("me") for repo in config["repos"]}
    return pageview.view(logfile.summary(state_dir, since, now), since, repos, mine, me, checked, now)


def with_page(config, status):
    """The dashboard's status read (/api/status) with the pulse page's words as "pulse": from its repos, your PRs, its
    working hours and its watcher's last finished check."""
    return dict(status, pulse=page(config, status["repos"], status["myPrs"], status["autoReview"]["hours"],
                                   status["watcher"].get("lastFinished"), clock.clock()))


def register(host):
    """Writes what moved after each check of the watcher (check); keeps the dashboard's visits (routes)."""
    host.on("check", lambda config, state_dir, at: record.after_check(host, config, state_dir, at))
    host.on("routes", lambda: routes.TABLE)
