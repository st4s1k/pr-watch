#!/usr/bin/env python3
"""An automatic update that waits for running jobs (the updates feature's wait, bin/updates/hold.py: update.json's
autoWait, with the jobs it waits for): its next try the moment one of them ends.

    jobwait.py retry      one try of the waiting update now (start() runs it, in its own session)

Where a job ends (a pass's end, also one run by hand: background.ended(); a Stop or End session: background.end(); a
pass stopped or a session gone between two checks: the review timer's turn) and where a wait is written (a job may
have ended meanwhile: the feature's wait_auto(), through bin/updatetop.py), ended() starts the next try at once when
a job the wait named runs no more: it installs, or writes the jobs still running. Not at the next look, up to 5 min
later. Two jobs that end together try one after the other, each on what runs then (bin/updates/auto.py: retry). It
stays with the top while the jobs are the review sessions' (bin/jobfiles.py), and its command line keeps its path:
an older install's start() runs the new release's by it.
"""
import os
import subprocess
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
import updatetop  # noqa: E402
from updates import api as updates  # noqa: E402


def ended(config):
    """Where a job ends: when the automatic update waits for jobs and one it named runs no more, start() now. Not with
    auto-update off, shut down, or the watcher not loaded (an uninstall that ends the sessions): no updates then.
    Never raises: the job's end goes on, and the next look tries anyway. True when started."""
    try:
        wait = updates.read_state(prwatch.HOST, config).get("autoWait") or {}
        if not wait.get("jobs") or not config.get("auto_update") or prwatch.off_state(config):
            return False
        running = {updates.job_named(job) for job in jobfiles.running(config)}
        return not set(wait["jobs"]) <= running and prwatch.agent_loaded(config["label"]) and start(config)
    except Exception:
        return False


def start(config):
    """`jobwait.py retry` of the installed copy, in its own session (the job that ended may close its window right
    after). Not from a version kept for the jobs (app-old): that is not the installed one, whose watcher tries at its
    next look. True when started."""
    here = os.path.realpath(HERE)
    if here.startswith(os.path.realpath(os.path.join(config["state_dir"], jobfiles.KEPT)) + os.sep):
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
