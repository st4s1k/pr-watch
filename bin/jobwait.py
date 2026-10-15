#!/usr/bin/env python3
"""An automatic update that waits for running jobs: its next try the moment one of them ends (bin/reviews/jobwait.py,
whose ended() is bound here to the app's Top, bin/reviewstop.py, for its callers until they move).

    jobwait.py retry      one try of the waiting update now (start() runs it, in its own session)

The command line stays at the top, and keeps its path: an older install's start() runs the new release's by it.
"""
import functools
import os
import subprocess
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import reviewstop  # noqa: E402
import updatetop  # noqa: E402
from updates import api as updates  # noqa: E402

ended = functools.partial(reviews.job_ended, reviewstop)


def start(config):
    """`jobwait.py retry` of the installed copy, in its own session (the job that ended may close its window right
    after). Not from a version kept for the jobs (app-old): that is not the installed one, whose watcher tries at its
    next look. True when started."""
    here = os.path.realpath(HERE)
    if here.startswith(os.path.realpath(os.path.join(config["state_dir"], reviews.KEPT_VERSIONS)) + os.sep):
        return False
    subprocess.Popen([sys.executable, os.path.join(here, "jobwait.py"), "retry"], stdin=subprocess.DEVNULL,
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True,
                     cwd=os.path.expanduser("~"))         # never the ended pass's folder: it goes with its window
    return True


def main():
    if sys.argv[1:] != ["retry"]:
        sys.exit(__doc__)
    config = prwatch.load()
    try:
        print(updates.retry(prwatch.HOST, updatetop, config)["message"])
    except Exception as failure:                       # nobody reads this process's output: the Errors panel does
        prwatch.report("updates", "error", f"Automatic update failed: {failure}", detail=traceback.format_exc(),
                       fix_hint="Use Update on the dashboard: it says what stands in the way.",
                       state_dir=config["state_dir"])


if __name__ == "__main__":
    main()
