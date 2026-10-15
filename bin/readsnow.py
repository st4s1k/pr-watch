"""What a running review reads, its old names (bin/reviews/readsnow.py: no second pass for the same head), bound to
the app's Top (bin/reviewstop.py) for their callers until they move."""
import functools
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from reviews import api as reviews  # noqa: E402
import reviewstop  # noqa: E402

THREAD, load = reviews.THREAD_FILES, reviews.load
already_read, private_pass, sessions_of = reviews.already_read, reviews.private_pass, reviews.sessions_of
reads_now = functools.partial(reviews.reads_now, reviewstop)
of_pass = functools.partial(reviews.pass_reads, reviewstop)
entry_reads = functools.partial(reviews.entry_reads, reviewstop)
thread_reads = functools.partial(reviews.thread_reads, reviewstop)
thread_busy = functools.partial(reviews.thread_busy, reviewstop)
