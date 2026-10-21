"""A finished window's old names (bin/reviews/sessionend.py: when a finished review's window closes, what
actions.log says then, what its card says once it has), bound to the app's Top (bin/reviewstop.py) for their
callers until they move."""
import functools
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from reviews import api as reviews  # noqa: E402
import reviewstop  # noqa: E402

finished = reviews.finished_line
closing = functools.partial(reviews.closing, reviewstop)
pass_closing = functools.partial(reviews.pass_closing, reviewstop)
close_why = functools.partial(reviews.close_why, reviewstop)
reopened_why = functools.partial(reviews.reopened_why, reviewstop)
window_wait = functools.partial(reviews.window_wait, reviewstop)
waiting_short, WAITS = reviews.waiting_short, reviews.WAITS
ended = functools.partial(reviews.window_ended, reviewstop)
forget = functools.partial(reviews.forget_ended, reviewstop)
past = functools.partial(reviews.past_session, reviewstop)
now = functools.partial(reviews.end_when_clean, reviewstop)
