"""What a session PR Watch starts for a pass does, in words, and how its pass finished: its start and end lines in
sessions.log (bin/reviews/: the log); the kind of pass it is, whose model and effort it gets. They read what only the top knows: the short passes (bin/shortpass.py), your
private review's record (bin/selfreview.py, bin/selfrecheck.py) and Review now (bin/reviews/fullreview.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from reviews.api import fullreview  # noqa: E402
from reviews import api as reviews  # noqa: E402
import selfrecheck  # noqa: E402
import selfreview  # noqa: E402
import shortpass  # noqa: E402

PRIVATE_JOBS = {"full": "private review", "recheck": "recheck", "description": "private review of the description"}


def job_of(config, record):
    """What a sessions.json record's session does, in words: a short pass (a conflict pass, a failing-check pass), your
    private review (a recheck after the first one, the description alone), else a review of someone else's PR (a full
    one when you asked). "review" for a private review whose record cannot be read: its start is still kept."""
    try:
        if shortpass.kind(record):
            return shortpass.noun(record)
        if record.get("private"):
            return PRIVATE_JOBS[selfrecheck.kind(selfreview.read(config, record.get("repo"), record.get("pr")), record)]
        return "full review" if fullreview.pressed(record) else "review"
    except Exception:
        return "review"


def pass_kind(config, repo_name, number, entry, private_kind):
    """The kind of pass a queue entry starts, for its model and effort (Settings → Reviews; the reviews' kind_of()):
    a short pass's, your private review's (private_kind: selfrecheck.kind()), else a review of someone else's PR, a
    recheck after a pass of this Mac ended, a full one when you asked (Review now)."""
    private = bool(entry.get("private"))
    return reviews.kind_of(shortpass.kind(entry), private and private_kind,
                           not private and reviews.latest(config, repo_name, number), fullreview.pressed(entry))


def finished(config, record):
    """A finished pass's end: "finished: 2 findings" for a private review that recorded its own, else "finished"."""
    if not record.get("private") or shortpass.kind(record):
        return "finished"
    review = selfreview.read(config, record.get("repo"), record.get("pr")) or {}
    found = review.get("findings") if str(review.get("reviewedAt") or "") >= str(record.get("startedAt") or "~") else None
    if not isinstance(found, list):
        return "finished"
    return f"finished: {len(found) or 'no'} finding{'' if len(found) == 1 else 's'}"
