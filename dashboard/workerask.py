"""The question before more workers (+ on a Review queue's head, or a Settings save that raises a number), asked
before anything is saved: "Add another PR-review worker?". A raise to at most ALWAYS_PAST workers stays quiet after a
yes for a while that grows (prwatch.raise_quiet(): 1 day, then 1 week, then 4 weeks); one past it always asks, also
in that quiet time, and says what each review of its queue took on this Mac (bin/reviews/memory.py).
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import prwatch  # noqa: E402
from reviews.api import reviewqueues as _reviewqueues  # noqa: E402
KINDS, WORKER = _reviewqueues.KINDS, _reviewqueues.WORKER
from reviews import api as reviews  # noqa: E402

ALWAYS_PAST = 4                                        # a raise to more workers than this always asks, with the cost
REVIEWS = {"prs": "PR reviews", "mine": "private reviews of your PRs"}   # "The average of the last 10 PR reviews."


def title(raised):
    """(the question's title, its yes): one more worker of one queue, several more, or more of both queues."""
    if len(raised) > 1:
        return "Add more workers?", "Add workers"
    [(queue, (old, new))] = raised.items()
    if new - old == 1:
        return f"Add another {WORKER[queue]} worker?", "Add a worker"
    return f"Add {new - old} more {WORKER[queue]} workers?", "Add workers"


def cost(config, queue):
    """What each review of `queue` took on this Mac: {"reviews" (the queue's reviews, in words), "mb", "of" (how many
    reviews the average counts)}; mb and of None while fewer than reviews.MEMORY_LEAST are known."""
    known = reviews.memory_per_review(config, KINDS[queue]) or {}
    return {"reviews": REVIEWS[queue], "mb": known.get("mb"), "of": known.get("reviews")}


def question(config, raised):
    """The question before `raised` (prwatch.at_once_raised(): {queue: (old, new)}) is saved, or None: nothing
    raised, or a raise within ALWAYS_PAST while a yes given before keeps it quiet. {"title", "sub", "yes" (its
    button), "costs" (cost() of each queue raised past ALWAYS_PAST), "least" (fewer known: not known yet), "always"
    (True: it asks every time), "past", "quietUntil" (when a yes now keeps it quiet until)}."""
    past = [queue for queue, (_, new) in raised.items() if new > ALWAYS_PAST]
    if not raised or not past and prwatch.raise_quiet(config):
        return None
    heading, yes = title(raised)
    quiet = prwatch.clock() + prwatch.raise_next_quiet(config)
    return {"title": heading, "yes": yes,
            "sub": f"{sum(new for _, new in raised.values())} reviews would run at the same time, each using your "
                   "Claude usage.",
            "costs": [cost(config, queue) for queue in past], "least": reviews.MEMORY_LEAST, "always": bool(past),
            "past": ALWAYS_PAST,
            "quietUntil": quiet.strftime(prwatch.STAMP)}
