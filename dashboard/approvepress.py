"""Approve on a card, and on its row in the panel: your approval, posted as you, at the head a pass of PR Watch
reviewed. Two marks of that pass offer it (bin/watch-prs.py mark): "ready", it found nothing outstanding and left the
approval to you (Approve by itself off), and "dropped", its findings stand and its lock took your approval at that
head out of GitHub's count: Approve again. DRY_RUN=1: says what it would post.

Why "dropped": the maintainer (2026-10-13) kept such an approval gone, as putting it back over standing findings
would be a false "approved", and wanted Approve again on the card instead, which approves only on a press."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import prwatch  # noqa: E402
from reviews.api import reviewmarks  # noqa: E402

DRY_RUN = os.environ.get("DRY_RUN") == "1"
OFFERS = ("ready", "dropped")                          # the marks a pass leaves that offer Approve at their head


def approve(config, state_dir, name, number, head):
    """Your approval at the head the PR's last pass offered it at (OFFERS). Only while the PR is open, its head is
    still that one, and a Full review (never Comments only or Not reviewed); the mark's offer goes once it is posted.
    Returns (ok, message)."""
    entry = next((c for c in config["repos"] if c["name"] == name), None)
    if entry is None or not isinstance(number, int) or not isinstance(head, str) or len(head) < 7:
        return False, "unknown repo or PR"
    what = f"{name} #{number}"
    mark = reviewmarks.read(state_dir, name).get(str(number)) or {}
    if not any(mark.get(key) for key in OFFERS) or not str(mark.get("head") or "").startswith(head):
        return False, f"{what}: its last pass did not leave it ready for approval at {head[:7]}: nothing posted"
    problem = prwatch.login_problem(entry["host"], entry["me"], "posted")
    if problem:                                           # another account would approve under its own name
        return False, f"{what}: {problem}"
    pr = prwatch.gh(entry["host"], "pr", "view", str(number), "-R", entry["repo"], "--json", "state,headRefOid,author",
                    timeout=60)
    if pr["state"] != "OPEN":
        return False, f"{what} is {pr['state'].lower()}: nothing posted"
    if pr["headRefOid"] != mark["head"]:
        return False, (f"{what}: a new push ({pr['headRefOid'][:7]}) since the review at {mark['head'][:7]}: "
                       "not approved; it gets its own review")
    level = prwatch.pr_settings(config, entry, (pr.get("author") or {}).get("login"))["pass_level"]
    if level != "full":
        return False, f"{what} is {prwatch.LEVEL_NAMES[level]}: no approval from pr-watch"
    if (name, number) in prwatch.live_claims(config):
        return False, f"{what}: a review is running on it: not approved"
    reviews = prwatch.gh(entry["host"], "api", f"repos/{entry['repo']}/pulls/{number}/reviews?per_page=100",
                         timeout=60) or []
    # (a hold the old Stale-main guard left says nothing about the code: an approval may lift it)
    mine = [review for review in reviews if (review.get("user") or {}).get("login") == entry["me"]
            and review.get("state") in ("APPROVED", "CHANGES_REQUESTED") and not prwatch.is_guard_ask(review)]
    if mine and mine[-1]["state"] == "CHANGES_REQUESTED":   # GitHub counts your latest: an approval would lift it
        kind = "a reviewing lock" if prwatch.is_lock(mine[-1]) else "your change request"
        return False, f"{what}: {kind} stands on it; an approval would lift it: not approved"
    if DRY_RUN:
        return True, f"{what}: would approve at {mark['head'][:7]} (dry run)"
    prwatch.gh(entry["host"], "api", f"repos/{entry['repo']}/pulls/{number}/reviews", "-f", "event=APPROVE",
               "-f", f"commit_id={mark['head']}", "-f", f"body=Approved: reviewed at {mark['head'][:7]}.", timeout=60)
    reviewmarks.change_at(state_dir, name, number, mark["head"], posted)
    prwatch.log_action(state_dir, f"{name} PR {number}: approved from the dashboard at {mark['head'][:7]}")
    return True, f"{what} approved at {mark['head'][:7]}"


def posted(mark):
    """The mark after your approval at its head: its offers gone, "approved" saying so on the card before the next
    check reads it on GitHub."""
    for key in OFFERS:
        mark.pop(key, None)
    mark["approved"] = mark["head"]
