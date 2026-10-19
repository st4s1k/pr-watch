"""The running jobs' old names (bin/reviews/jobfiles.py: the jobs that run now, what Update does to them, the
sessions' links to pr-watch's scripts), bound to the app's Top (bin/reviewstop.py) for their callers until they
move."""
import functools
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from reviews import api as reviews  # noqa: E402
import reviewstop  # noqa: E402

link, keep, prune = reviews.link_scripts, reviews.keep_for_jobs, reviews.prune_links
scripts, libfile, ctl, ctl_tools, script_tools = (reviews.job_scripts, reviews.libfile_path, reviews.ctl_script,
                                                  reviews.ctl_tools, reviews.script_tools)
running = functools.partial(reviews.running_jobs, reviewstop)
stop = functools.partial(reviews.stop_jobs, reviewstop)
