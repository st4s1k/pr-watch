"""Which of a reviewer's reviews GitHub counts in a PR's review decision: the latest decisive one (an approval, a
change request or a dismissal; a comment changes nothing). A dismissed review counts too: what it covered does not
come back.

Why: end-pass said "already approved at this head" on a PR that asked for a review. The pass's own lock, dismissed
after an earlier approval at that head, was the latest that counted, and the approval no longer did."""

DECISIVE = ("APPROVED", "CHANGES_REQUESTED", "DISMISSED")   # the review states GitHub counts; COMMENTED is not one


def by_time(reviews):
    return sorted(reviews, key=lambda r: (r.get("submitted_at") or "", r["id"]))


def decisive_of(reviews, login):
    """`login`'s decisive reviews, oldest first: GitHub counts only the last one."""
    return [r for r in by_time(reviews) if r["user"]["login"] == login and r["state"] in DECISIVE]


def dropped_by(reviews, login, lock, head):
    """`login`'s approval at `head` that the review `lock` (its id) took out of the count, or None: the approval was
    the decisive review just before the lock, and the lock is still the last one (none came after it)."""
    mine = decisive_of(reviews, login)
    if len(mine) < 2 or str(mine[-1]["id"]) != str(lock):
        return None
    before = mine[-2]
    return before if before["state"] == "APPROVED" and before.get("commit_id") == head else None
