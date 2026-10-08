"""Who reviewed a PR, as the pulse compares it from one check to the next: each person's latest review of each kind,
with the commit it was given on and when. The cards' read keeps it with each PR (bin/cardread.py: "verdicts"), from
the reviews it reads anyway."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import reviewbody  # noqa: E402

KINDS = {"APPROVED": "approved", "CHANGES_REQUESTED": "reviewed", "COMMENTED": "reviewed"}   # dismissed, pending: none


def verdicts(reviews, author):
    """{login: {"approved" | "reviewed": {"commit" (7 characters), "at"} of that person's latest review of that
    kind}}. An approval with no text counts; the PR author's own replies, a pr-review lock, the old guard's hold and
    a dismissed review do not."""
    found = {}
    for review in sorted(reviews or [], key=lambda review: review.get("submitted_at") or ""):
        login, kind = (review.get("user") or {}).get("login"), KINDS.get(review.get("state"))
        if not login or not kind or login == author or reviewbody.is_lock(review) or reviewbody.is_guard_ask(review):
            continue
        found.setdefault(login, {})[kind] = {"commit": str(review.get("commit_id") or "")[:7],
                                             "at": review.get("submitted_at") or ""}
    return found
