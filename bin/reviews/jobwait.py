"""An automatic update that waits for running jobs (the updates feature's wait, bin/updates/hold.py: update.json's
autoWait, with the jobs it waits for): its next try the moment one of them ends.

Where a job ends (a pass's end, also one run by hand: background.ended(); a Stop or End session: background.end(); a
pass stopped or a session gone between two checks: the review timer's turn) and where a wait is written (a job may
have ended meanwhile: the feature's wait_auto(), through bin/updatetop.py), ended() starts the next try at once when
a job the wait named runs no more: it installs, or writes the jobs still running. Not at the next look, up to 5 min
later. Two jobs that end together try one after the other, each on what runs then (bin/updates/auto.py: retry). The
try itself is the top's (top.py: retry_update(), `bin/jobwait.py retry`, whose path an older install's start runs).
"""
from __future__ import annotations

import sys
from typing import Any, Dict

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews import jobfiles  # noqa: E402
from reviews.top import Top  # noqa: E402
from updates import api as updates  # noqa: E402


def ended(top: Top, config: Dict[str, Any]) -> bool:
    """Where a job ends: when the automatic update waits for jobs and one it named runs no more, its next try now
    (the top's retry_update()). Not with auto-update off, shut down, or the watcher not loaded (an uninstall that ends
    the sessions): no updates then. Never raises: the job's end goes on, and the next look tries anyway. True when
    started."""
    try:
        wait = top.update_wait(config) or {}
        if not wait.get("jobs") or not config.get("auto_update") or top.off_state(config):
            return False
        running = {updates.job_named(job) for job in jobfiles.running(top, config)}
        return not set(wait["jobs"]) <= running and top.agent_loaded(config["label"]) and top.retry_update(config)
    except Exception:
        return False
