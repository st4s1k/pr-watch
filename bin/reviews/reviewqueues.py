"""The two review queues, each with its own workers (auto_review.at_once, prwatch.AT_ONCE_QUEUES): "prs", other
people's PRs, and "mine", the private reviews of your own PRs. Which queue a pass or a queued PR is in, and which
kinds of session (bin/reviews/models.py) are the reviews of each.
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from reviews import api as reviews  # noqa: E402

WORKER = {"prs": "PR-review", "mine": "My PRs"}        # a queue's worker, in words: "Add another PR-review worker?"
KINDS = {"prs": ("full", "recheck"),                   # someone else's PR: a full review or its recheck
         "mine": tuple(reviews.PRIVATE_KINDS.values())}  # yours: each private pass's kind


def queue_of(entry):
    """The queue a pass or a queued PR is in: "mine" (a private review of your own PR), else "prs"."""
    return "mine" if entry.get("private") else "prs"
