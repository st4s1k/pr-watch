#!/usr/bin/env python3
"""An automatic update that waits for running jobs (bin/update.py wait_auto(): update.json's autoWait, with the jobs
it waits for): the jobs it waits for now, and its next try the moment one of them ends.

    jobwait.py retry      one try of the waiting update now (start() runs it, in its own session)

The Update button's hover and its dialog name the jobs that run at that moment (live()), never the list written
when the wait began: a channel closed since is not named, and with none left the dialog says "nothing runs now:
installing" and installs. Where a job ends (a pass's end, also one run by hand: background.ended(); a Stop or End
session: background.end(); a pass stopped or a session gone between two checks: the review timer's turn; a channel
closed: channel.close()) and where a wait is written (a job may have ended meanwhile: update.wait_auto()), ended()
starts the next try at once when a job the wait named runs no more: it installs, or writes the jobs still running.
Not at the next look, up to 5 min later. Two jobs that end together try one after the other, each on what runs then.
"""
import os
import subprocess
import sys
import time
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from filelock import locked  # noqa: E402
import jobfiles  # noqa: E402
import prwatch  # noqa: E402

NOTHING = "nothing it waited for runs now"             # the why of a wait whose jobs all ended
TRIES = 3                                              # a try that met another update's lock waits for it, then again


def live(config, wait):
    """`wait` (update.json's autoWait) with its jobs and its why as they are now: [] and NOTHING when none runs. A
    wait for something else (a download that failed its checks: no jobs), or a listing that fails, as written."""
    if not wait or wait.get("jobs") is None:
        return wait
    try:
        running = jobfiles.running(config)
    except Exception:                                  # ps or a session's file: the wait as written, never no button
        return wait
    return dict(wait, jobs=[jobfiles.named(job) for job in running], why=jobfiles.why(running) if running else NOTHING)


def ended(config):
    """Where a job ends: when the automatic update waits for jobs and one it named runs no more, start() now. Not with
    auto-update off, shut down, or the watcher not loaded (an uninstall that ends the sessions): no updates then.
    Never raises: the job's end goes on, and the next look tries anyway. True when started."""
    try:
        import update                                  # here: update.py imports this module
        wait = update.read_state(config).get("autoWait") or {}
        if not wait.get("jobs") or not config.get("auto_update") or prwatch.off_state(config):
            return False
        running = {jobfiles.named(job) for job in jobfiles.running(config)}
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


def retry(config):
    """update.auto() now, one try at a time. One that met another update's lock (the watcher's look, which may only
    decide to wait on what ran before) waits until that update is done, then tries again. One with nothing to do (up
    to date: Update was pressed meanwhile; auto-update off) drops the wait, or each job's end would try again for
    nothing. Returns auto()'s answer."""
    import update
    with locked(os.path.join(config["state_dir"], ".jobwait")):
        for _ in range(TRIES):
            answer = update.auto(config)
            if answer["action"] != "busy":
                break
            while update.installing_now(config):
                time.sleep(1)
        if answer["action"] == "none":
            update.remember(config, autoWait=None)
    return answer


def main():
    if sys.argv[1:] != ["retry"]:
        sys.exit(__doc__)
    config = prwatch.load()
    try:
        print(retry(config)["message"])
    except Exception as failure:                       # nobody reads this process's output: the Errors panel does
        prwatch.report("updates", "error", f"Automatic update failed: {failure}", detail=traceback.format_exc(),
                       fix_hint="Use Update on the dashboard: it says what stands in the way.",
                       state_dir=config["state_dir"])


if __name__ == "__main__":
    main()
