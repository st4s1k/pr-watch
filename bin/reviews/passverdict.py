"""What a pass of a PR's level may end with: the "verdict:" line bin/watch-prs.py start-pass prints, which the
pr-review skill follows. end-pass holds it (watch-prs.py verdict_refused())."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from reviews import reviewthreads, triagenote  # noqa: E402

STATUS_HINT = "Nothing blocks: only the lock's last status (what the review did) is not shown on the PR."
VERDICT_HINT = ("The review's comments are on the PR; only its verdict is missing. Read them on the PR (the link) "
                "and approve or answer there.")
APPROVE_HINT = "Nothing outstanding: approve it on its card, under Ready for your approval."
NOTE_HINT = ("The review's comments are on the PR; only its triage note is missing. The next pass on it (after a "
             "push or a reply) posts a new one.")
MARK_HINT = "Nothing to do: the next check may start another pass on this head by itself."


def verdict_hint(ready):
    """What the card's problem says when the verdict could not be posted: ready, the approval is the person's."""
    return APPROVE_HINT if ready else VERDICT_HINT


def left_open(threads, started, note=None):
    """How many of the review's comments the verdict counts as left open: the open threads, the replies since
    `started` (the pass's start) in threads the author resolved, and the triage note's (the file at `note`) asks as one only when nothing else is counted: the
    note normally restates the open threads, so it would count a finding twice."""
    opened = reviewthreads.thread_marks(threads)["open"] + reviewthreads.replies_since(threads, started)
    if note and not opened:
        with open(note) as source:
            opened += triagenote.has_open_items(source.read())
    return opened


def stacked(into_default):
    """True when the PR is into another branch than the default. into_default() may ask GitHub; a base that cannot be
    read is not stacked: the verdict goes as before."""
    try:
        return not into_default()
    except Exception:
        return False


def stacked_refused(verdict, into_default):
    """Why end-pass refuses --verdict approve, or None: a stacked PR (into another branch) is never approved."""
    if verdict == "approve" and stacked(into_default):
        return ("it is into another branch than the default one: a stacked PR is never approved; end with "
                "--verdict comment")
    return None


def line(settings, into_default=lambda: True):
    """What a pass of this level may end with, for start-pass's output (the skill follows it)."""
    if settings["pass_level"] == "comments":
        return ("Comments only: post findings in COMMENT reviews, never a REQUEST_CHANGES of your own (the lock is "
                "pr-watch's) or APPROVE; end with end-pass --verdict comment")
    if stacked(into_default):
        return ("Stacked PR (into another branch): never approved, the approval is never offered. Nothing outstanding: "
                "end-pass --verdict comment; findings stand: --verdict request" + triagenote.ALONE)
    if settings["auto_approve"]:
        return "nothing outstanding: end-pass --verdict approve; findings stand: --verdict request" + triagenote.ALONE
    return (f"Approve by itself is off (set by {settings['why']['auto_approve']}): the approval is the person's. "
            "Nothing outstanding: end-pass --verdict comment (\"ready for approval\"); findings stand: --verdict request"
            + triagenote.ALONE)
