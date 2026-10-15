"""The rogue sessions' old names (bin/reviews/rogue.py: looked for at every check and on the Sessions sheet, End it
on a red row), bound to the app's Top (bin/reviewstop.py) for their callers until they move."""
import functools
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from reviews import api as reviews  # noqa: E402
import reviewstop  # noqa: E402

windows, own, records, count = reviews.rogue_windows, reviews.own_parts, reviews.held_sessions, reviews.rogue_count
scan = functools.partial(reviews.rogue_scan, reviewstop)
rogues = functools.partial(reviews.rogue_rows, reviewstop)
check = functools.partial(reviews.rogue_check, reviewstop)
end_it = functools.partial(reviews.end_rogue, reviewstop)
