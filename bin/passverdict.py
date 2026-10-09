"""What a pass of a PR's level may end with: the "verdict:" line bin/watch-prs.py start-pass prints, which the
pr-review skill follows. end-pass holds it (watch-prs.py verdict_refused())."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import triagenote  # noqa: E402


def line(settings):
    """What a pass of this level may end with, for start-pass's output (the skill follows it)."""
    if settings["pass_level"] == "comments":
        return ("Comments only: post findings in COMMENT reviews, never a REQUEST_CHANGES of your own (the lock is "
                "pr-watch's) or APPROVE; end with end-pass --verdict comment")
    if settings["auto_approve"]:
        return "nothing outstanding: end-pass --verdict approve; findings stand: --verdict request" + triagenote.ALONE
    return (f"Approve by itself is off (set by {settings['why']['auto_approve']}): the approval is the person's. "
            "Nothing outstanding: end-pass --verdict comment (\"ready for approval\"); findings stand: --verdict request"
            + triagenote.ALONE)
