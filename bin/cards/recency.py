"""A card's last activity: when its PR last moved, the newest of what the cards' read and the watcher saw. The page
lists every band newest first by it, and the card's age is its time. The maintainer: "sort pr cards by recency,
newest on top, not by tab order".
"""
import os
import sys
from datetime import datetime, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "bin"))
from core import clock, log  # noqa: E402

LINE = "pr PR 0: "                                     # log.describe() reads a whole log line: any PR's will do


def moment(text):
    """A GitHub or log time ("2026-10-06T09:00:00Z", also with a fraction or an offset) in UTC; None when it is not
    one."""
    try:
        found = datetime.fromisoformat(str(text).replace("Z", "+00:00"))
    except ValueError:
        return None
    return found.astimezone(timezone.utc) if found.tzinfo else None


def resolved(events):
    """The times of the watcher's events.log lines ([(time, reason, decision)]) that say a thread was resolved:
    GitHub's updatedAt does not count a resolve. Its other lines are not read: each is stamped when a check saw it (a
    first look logs every open PR as new), and GitHub's own time of a push, a reply or an opening is in updatedAt."""
    return [at for at, reason, *_ in events or () if log.describe(f"{LINE}{reason}")["kind"] == "resolved"]


def last(pr, events=()):
    """When the PR last moved: the latest of GitHub's updatedAt (a push, a comment or review, a title or description
    edit, its opening), its open change request, the required check that turned red, a red Stale main check, and a
    thread resolved (resolved()). None when none of them is known."""
    stale = pr.get("staleMain") or {}
    found = [pr.get("updatedAt"), pr.get("changesAt"), (pr.get("ci") or {}).get("redAt"),
             stale.get("at") if stale.get("state") == "red" else None] + resolved(events)
    known = [at for at in map(moment, filter(None, found)) if at]
    return max(known).strftime(clock.STAMP) if known else None
