"""The running jobs an update waits for, in words: a job named in a sentence, why a release does not install now, a
job's row in the Update dialog, and an automatic update's wait with the jobs that run at this moment (never the list
written when it began: a pass ended since is not named, and with none left the dialog says "nothing runs now:
installing"). A job is {"pr": "api #212" (None: a review run by hand), "kind", "step", "stop", "kept"}: the top
lists them (Top.running_jobs)."""
from __future__ import annotations

import sys
from typing import List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from updates.top import Top  # noqa: E402

NOTHING = "nothing it waited for runs now"             # the why of a wait whose jobs all ended


def named(job: dict) -> str:
    """A job in a sentence: "the review of api #212", "a review run by hand"."""
    return f"the {job['kind']} of {job['pr']}" if job["pr"] else f"a {job['kind']}"


def why(jobs: List[dict]) -> str:
    """Why a release that changes job files does not install now."""
    names = [named(job) for job in jobs]
    listed = names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]
    return f"it changes the review machinery while {listed} {'runs' if len(names) == 1 else 'run'}"


def row(job: dict) -> str:
    """A job as the Update dialog lists it: "api #212 · step 4/6 Find"; one whose files are not kept (a review run by
    hand) says it goes on with the new ones."""
    return f"{job['pr'] or 'by hand'} · {job['step'] or job['kind']}" + ("" if job["kept"] else " · goes on with the new files")


def live(top: Top, config: dict, wait: Optional[dict]) -> Optional[dict]:
    """`wait` (update.json's autoWait) with its jobs and its why as they are now: [] and NOTHING when none runs. A
    wait for something else (a download that failed its checks: no jobs), or a listing that fails, as written."""
    if not wait or wait.get("jobs") is None:
        return wait
    try:
        running = top.running_jobs(config)
    except Exception:                                  # ps or a session's file: the wait as written, never no button
        return wait
    return dict(wait, jobs=[named(job) for job in running], why=why(running) if running else NOTHING)
