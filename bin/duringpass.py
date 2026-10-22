"""What others wrote while a review pass ran: news after the pass, never lost. A pass's mark is stamped with its end,
and news is only what comes after the mark, so a comment, a change request or a resolved thread that landed during the
pass would be skipped. end-pass (bin/watch-prs.py mark) asks here, and stamps the mark with the pass's start when
something landed."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import cardread  # noqa: E402
import prwatch  # noqa: E402
from resolvedby import resolved_since  # noqa: E402
from reviews import api as passes  # noqa: E402
from reviews.api import reviewthreads as _reviewthreads  # noqa: E402
my_threads, thread_marks = _reviewthreads.my_threads, _reviewthreads.thread_marks


def threads_at_start(repo, number):
    """The reviewer's threads as a pass begins (what a mark keeps), for the resolves of its time to be told from the
    ones before it. None when GitHub does not answer: those resolves are not reported, as before."""
    try:
        return thread_marks(my_threads(repo, number))
    except Exception:
        return None


def landed(repo, number, started, baseline):
    """True when someone but the reviewer commented, replied, reviewed or resolved a thread of the reviewer's after
    `started` (the pass's start, "%Y-%m-%dT%H:%M:%SZ"); `baseline`: threads_at_start's. Never raises: a read that
    fails says no, and the mark keeps the pass's end."""
    if not started:
        return False
    try:
        reviews = cardread.reviews_of(repo, str(number))
        seen = {"at": started, "threads": baseline}
        return bool(passes.others_since(prwatch.gh, repo, number, seen, reviews, {})
                    or resolved_since(repo, number, seen, reviews, {}))
    except Exception:
        return False
