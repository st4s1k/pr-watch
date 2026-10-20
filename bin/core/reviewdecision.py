"""Which of a reviewer's reviews GitHub counts in a PR's review decision: the latest decisive one (an approval, a
change request or a dismissal; a comment changes nothing). A dismissed review counts too: what it covered does not
come back. latest(): each person's latest review from gh's JSON, also when GitHub leaves latestReviews empty.

Why: end-pass said "already approved at this head" on a PR that asked for a review. The pass's own lock, dismissed
after an earlier approval at that head, was the latest that counted, and the approval no longer did."""
from __future__ import annotations

from typing import Any, Dict, Iterable, List, Optional, Union

Review = Dict[str, Any]                                # one review as GitHub's REST gives it: id, user, state, …

DECISIVE = ("APPROVED", "CHANGES_REQUESTED", "DISMISSED")   # the review states GitHub counts; COMMENTED is not one


def by_time(reviews: Iterable[Review]) -> List[Review]:
    return sorted(reviews, key=lambda r: (r.get("submitted_at") or "", r["id"]))


def decisive_of(reviews: Iterable[Review], login: str) -> List[Review]:
    """`login`'s decisive reviews, oldest first: GitHub counts only the last one."""
    return [r for r in by_time(reviews) if r["user"]["login"] == login and r["state"] in DECISIVE]


def dropped_by(reviews: Iterable[Review], login: str, lock: Union[int, str], head: str) -> Optional[Review]:
    """`login`'s approval at `head` that the review `lock` (its id) took out of the count, or None: the approval was
    the decisive review just before the lock, and the lock is still the last one (none came after it)."""
    mine = decisive_of(reviews, login)
    if len(mine) < 2 or str(mine[-1]["id"]) != str(lock):
        return None
    before = mine[-2]
    return before if before["state"] == "APPROVED" and before.get("commit_id") == head else None


def _with_commit(review: Dict[str, Any], reviews: List[Dict[str, Any]]) -> Dict[str, Any]:
    """An approval whose commit latestReviews leaves empty, with the commit of that reviewer's newest approval in
    `reviews` (oldest first); no commit there either: as it was.
    Why: GitHub Enterprise gave an approval of the head an empty commit (2026-10-20), so Merge found no approval."""
    if review.get("state") != "APPROVED" or (review.get("commit") or {}).get("oid"):
        return review
    login = (review.get("author") or {}).get("login")
    for other in reversed(reviews):
        oid = (other.get("commit") or {}).get("oid")
        if oid and other.get("state") == "APPROVED" and (other.get("author") or {}).get("login") == login:
            return {**review, "commit": {"oid": oid}}
    return review


def latest(pr: Dict[str, Any]) -> List[Dict[str, Any]]:
    """gh's latestReviews of `pr`, with each reviewer it leaves out taken from its reviews: their last decisive review,
    else their last one (gh's shape: author {login}, state, commit {oid}, submittedAt).
    Why: GitHub Enterprise gave a PR an empty latestReviews while its reviews held a teammate's approval of
    the head (2026-10-16), so Merge waited for an approval it had and Ready asked them to review again."""
    reviews = sorted((r for r in pr.get("reviews") or [] if isinstance(r, dict)),
                     key=lambda r: r.get("submittedAt") or "")
    kept = [_with_commit(r, reviews) for r in pr.get("latestReviews") or [] if isinstance(r, dict)]
    seen = {(r.get("author") or {}).get("login") for r in kept}
    last: Dict[str, Dict[str, Any]] = {}
    for review in reviews:
        login = (review.get("author") or {}).get("login")
        if not login or login in seen or review.get("state") == "PENDING":
            continue
        if review.get("state") in DECISIVE or (last.get(login) or {}).get("state") not in DECISIVE:
            last[login] = review
    return kept + list(last.values())
