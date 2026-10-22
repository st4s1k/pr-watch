"""A pass's approval on GitHub, for bin/watch-prs.py end-pass: whether one may go up, posting it, and putting back
the approval of ours that the pass's own lock took out of the count, also where a lock comes off outside end-pass;
with findings that stand it stays gone, and the card offers Approve again (stays_dropped()).

Why: Errors record 974fdf82e2be (2026-10-12): a Comments-only pass dropped the approval that stood at its head. Its
lock came after the approval, so dismissing the lock left no approval that counted, and only --verdict approve
posted one again."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cardread  # noqa: E402
import prwatch  # noqa: E402
from core import reviewdecision  # noqa: E402
from reviews.api import reviewmarks  # noqa: E402

ALREADY = "already approved at this head"
BACK_HINT = "Your approval from before the review no longer counts: approve the PR again (the link)."
UNCHECKED = "approval from before the pass not checked"
READ_HINT = "The review could not tell if your approval from before it still counts: look on the PR (the link)."


class NotPutBack(Exception):
    """Why our approval from before the pass was not put back or not checked, with the Errors panel's hint for it."""

    def __init__(self, why, hint):
        super().__init__(why)
        self.hint = hint


def problem(repo, number, pr, head):
    """Why no approval may go up now, or None: its head moved since the pass read it, or ours is already there and
    counts (end-pass run again; not when the pass's own lock was dismissed after it: bin/core/reviewdecision.py)."""
    if pr["headRefOid"] != head:
        return f"its head moved to {pr['headRefOid'][:7]} since the pass read {head[:7]}: review the push first"
    mine = reviewdecision.decisive_of(cardread.reviews_of(repo, number), repo["me"])
    if mine and mine[-1]["state"] == "APPROVED" and mine[-1].get("commit_id") == head:
        return ALREADY
    return None


def post(repo, number, pr, head):
    """Posts our approval at `head`: True; False when its answer was lost but it landed. Raises when it did not."""
    try:
        prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews", "-f", "event=APPROVE", "-f",
                   f"commit_id={head}", timeout=60)
        return True
    except Exception:
        try:                                          # sent before its answer was lost: it may have landed
            landed = problem(repo, number, pr, head) == ALREADY
        except Exception:
            landed = False
        if not landed:
            raise
        return False


def dropped(repo, number, pr, head, lock):
    """Our approval at `head` that dismissing the pass's lock (its id) took out of the count, or None: no lock taken
    off, the PR closed, its head moved, no approval before the lock, one at an older head, or ours came again after
    the lock. Raises NotPutBack when the PR or its reviews were not read."""
    if not lock or pr.get("state") in ("MERGED", "CLOSED"):
        return None
    if pr.get("state") != "OPEN":                     # end-pass could not read the PR
        raise NotPutBack(f"{UNCHECKED}: the PR was not read", READ_HINT)
    if pr.get("headRefOid") != head:
        return None
    try:
        reviews = cardread.reviews_of(repo, number)
    except Exception as failure:
        raise NotPutBack(f"{UNCHECKED}: the reviews were not read ({prwatch.one_line(failure, 160)})",
                         READ_HINT) from failure
    return reviewdecision.dropped_by(reviews, repo["me"], lock, head)


def stays_dropped(repo, number, pr, head, lock):
    """For a pass whose findings stand (--verdict request), which puts nothing back: (`head` when its lock took our
    approval there out of the count, for the PR's mark: the card says so and offers Approve again, else None; what
    to say, or ""). A PR or reviews not read only leave the card without it: nothing on GitHub is wrong."""
    try:
        gone = dropped(repo, number, pr, head, lock)
    except NotPutBack as failure:
        return None, f"{failure}: the card does not offer Approve again"
    if not gone:
        return None, ""
    return head, f"your approval at {head[:7]} stays dropped: the findings stand; the card offers Approve again"


def lock_off_later(config, repo, number, lock, pr):
    """stays_dropped for a lock end-pass left on a pass whose findings stood, taken off at its one more try
    (bin/locksleft.py): the PR's mark at its head, which that end-pass wrote, then says so. Returns what to say, or
    "" (also when the mark is at another head: a push since, which gets its own review)."""
    head = pr.get("headRefOid") or ""
    gone, said = stays_dropped(repo, number, pr, head, lock)
    if gone and not reviewmarks.change_at(config["state_dir"], repo["name"], number, head,
                                          lambda mark: mark.update(dropped=head)):
        return ""
    return said


def put_back(repo, number, pr, head, lock):
    """Posts our approval at `head` again when dismissing the pass's lock (its id) took it out of the count
    (dropped()): only what stood before the pass, never a new one. Returns what it did, or "" when nothing was
    dropped. Raises NotPutBack, its words for the Errors panel."""
    if not dropped(repo, number, pr, head, lock):
        return ""
    try:
        post(repo, number, pr, head)
    except Exception as failure:
        raise NotPutBack(f"approval not put back: {prwatch.one_line(failure, 160)}", BACK_HINT) from failure
    return f"your approval at {head[:7]} put back: dismissing the lock had dropped it"


def after_lock_off(config, repo, number, lock, source, group, pr=None):
    """put_back for a lock taken off outside end-pass: Stop review or a session that died (bin/stoppedlock.py), the
    one more try of a lock end-pass left (bin/locksleft.py) and a lock that landed after a lost answer (start-pass in
    bin/watch-prs.py). At the PR's head now: `pr` (its state and headRefOid) is read here unless given. A failure is
    one record in the Errors panel with its hint, under `source` and `group`. Returns what it did or why not, or ""
    when nothing was dropped.

    Why: the review of the build that made end-pass put it back (2026-10-12): a Stop took the lock off as well, and
    the PR asked for a review again."""
    if not lock:
        return ""
    if pr is None:
        try:
            pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                            "state,headRefOid", timeout=60) or {}
        except Exception:
            pr = {}                                   # put_back says the PR was not read
    try:
        return put_back(repo, number, pr, pr.get("headRefOid") or "", lock)
    except NotPutBack as failure:
        prwatch.report(source, "error", f"{repo['name']} PR {number}: {failure}", fix_hint=failure.hint,
                       link=prwatch.pr_url(repo, number), state_dir=config["state_dir"], group=group)
        return str(failure)
