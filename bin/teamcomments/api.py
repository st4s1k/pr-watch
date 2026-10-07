"""The teammates' comments feature: a teammate's open review thread on a PR of yours shows on its My PRs card as a
finding, "from <login>", and a change request turns the card amber (README.md beside it: what it takes, what it
gives, the files it owns). register(host) plugs it in; the dashboard calls card() for each card, the carry take() for
what your session is told with the PR's Auto-fix on (bin/teamcarry.py)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import cards, marks, read, routes, told  # noqa: E402

FOLDER, MARK, MARKS = read.FOLDER, routes.MARK, marks.MARKS
card = cards.card                                      # (state_dir, repo name, number) -> the card's part, or None
take = told.take                                       # (state_dir, repo name, number, ready) -> the ones to tell
found, marked = read.read, marks.of                    # (state_dir) -> the read, your marks: card() takes them


def after_check(host, config, state_dir, at):
    """The check's turn: your PRs that moved read again, the marks and the told comments of what is gone dropped.
    Never raises."""
    read.refresh(host, config, state_dir, at)
    try:
        now = read.read(state_dir)
        marks.prune(state_dir, now)
        told.prune(state_dir, now)
    except OSError:                                       # tried again at the next check
        pass


def register(host):
    """Reads your PRs' teammates' comments after each check of the watcher (check) and keeps the card's marks
    (routes)."""
    host.on("check", lambda config, state_dir, at: after_check(host, config, state_dir, at))
    host.on("routes", routes.table)
