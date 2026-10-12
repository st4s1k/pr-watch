"""A stopped pass's "reviewing" lock taken off its PR, for bin/background.py: Stop review, a session that died or ran
out of time, a window closed while a recheck ran. Then the approval of ours the lock took out of the count goes back
(bin/passapproval.py), as end-pass does.

Why: the review of the build that made end-pass put the approval back (2026-10-12): you approved at the head, a pass
started, you pressed Stop, and the lock came off with the PR asking for a review again."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import passapproval  # noqa: E402
import prwatch  # noqa: E402
import refusals  # noqa: E402


def take_off(config, repo, number, why):
    """Dismisses our "reviewing" locks on one PR: a pass that was stopped leaves its lock, and it blocks the merge.
    Nothing while gh posts as someone else. Then our approval the last of them dropped goes back (a failure there is
    one record in the Errors panel), only when that lock is a stopped pass's own: a finished one is an ended pass's
    whose end could not take it off, and its findings may stand. Returns (why the locks are not off, or ""; what the
    put back did, or "")."""
    problem = prwatch.login_problem(repo["host"], repo["me"], "dismissed")
    if problem:
        return problem, ""
    reviews = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100", timeout=60) or []
    locks = [review for review in reviews if review["user"]["login"] == repo["me"]
             and review["state"] == "CHANGES_REQUESTED" and prwatch.is_lock(review)]
    failures = prwatch.dismiss_reviews(repo, number, locks, f"Lock off: the review pass was {why}; it no longer holds the merge.")
    if failures:
        return "; ".join(failures), ""
    stopped = locks[-1]["id"] if locks and not prwatch.is_finished_lock(locks[-1]) else None
    return "", passapproval.after_lock_off(config, repo, number, stopped, refusals.SOURCE,
                                           f"stopped-pass:{repo['name']}#{int(number)}:approval")
