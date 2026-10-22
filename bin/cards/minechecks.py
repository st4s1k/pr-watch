"""My PRs' CI checks: a PR of yours gets its failing checks ("ci", cardread.ci_of) as others' PRs do, from the same
query (cardread.checks_of, which alone says whether GitHub requires a check), but only when something moved since
the last check read them: its head, its updatedAt, or its checks as the PR list shows them (a check that ends or runs
again moves neither of the others). Else its card keeps the last check's "ci". Nothing goes to GitHub.
"""
import hashlib
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import checkstate  # noqa: E402

FIELDS = ("__typename", "name", "context", "status", "conclusion", "state", "startedAt", "completedAt")


def key(pr):
    """What the card's checks were read at, in 16 characters: the PR's head and updatedAt, and each check of the PR
    list's statusCheckRollup (its name, state and times), but the repo's Stale main check, which is not CI and is
    posted again on every PR whenever main moves."""
    checks = sorted(json.dumps([item.get(field) for field in FIELDS]) for item in pr.get("statusCheckRollup") or []
                    if checkstate.stale_main_of([item]) is None)
    said = json.dumps([pr.get("headRefOid"), pr.get("updatedAt"), checks])
    return hashlib.sha256(said.encode()).hexdigest()[:16]


def kept(before):
    """{number: the last check's "ci"} of the cards it read whole (before: their "mine"), each with its checksKey."""
    return {pr["number"]: (pr["checksKey"], pr["ci"]) for pr in before or []
            if isinstance(pr.get("ci"), dict) and pr.get("checksKey") and isinstance(pr.get("number"), int)}


def wanted(mine, last):
    """The numbers of your PRs whose checks are read this time: those whose key moved since the last check (last:
    kept())."""
    return [pr["number"] for pr in mine if (last.get(pr["number"]) or (None,))[0] != pr["checksKey"]]


def ci(pr, read, last):
    """A PR of yours's "ci": as read now (read: {number: cardread.ci_of}), else as the last check read it."""
    return read[pr["number"]] if pr["number"] in read else last[pr["number"]][1]
