"""A start between two checks, its old names (bin/reviews/startsoon.py: a queued review starts while its queue has a
free worker), bound to the app's Top (bin/reviewstop.py) for their callers until they move. Light: the LaunchAgent's
tick loads it every 10 s (prwatch.check_due), and the Top loads background only to start."""
import functools
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from reviews import api as reviews  # noqa: E402
import reviewstop  # noqa: E402

FREED = reviews.FREED
needs_of, freed, stepped = reviews.needs_of, reviews.worker_freed, reviews.start_stepped
queue_events = functools.partial(reviews.queue_events, reviewstop)
free = functools.partial(reviews.worker_free, reviewstop)
after_look = functools.partial(reviews.after_look, reviewstop)
due = functools.partial(reviews.start_due, reviewstop)
