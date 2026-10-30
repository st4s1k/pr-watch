"""A ticket start's process, seen from outside: its output goes to start.log in the ticket's folder and its process id
to start.pid beside it (kept by ticketstart.spawn()). The start prints a "step: <what>" line before each step
(step()); sweep() asks stopped() of a "starting" record: a process that is gone while the start is not done is over
at once, with the last step it reached and the error line it left."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import alive  # noqa: E402
from tickets import work  # noqa: E402

LOG, PID = "start.log", "start.pid"
STEP = "step: "


def path(state_dir: str, key: str, name: str) -> str:
    """The file `name` in the ticket's folder."""
    return os.path.join(work.folder(state_dir, key), name)


def step(what: str) -> None:
    """The start's next step, to its output (the log), at once."""
    print(STEP + what, flush=True)


def kept(state_dir: str, key: str, pid: int) -> None:
    """The start's process id, for stopped(); a new start's log begins empty."""
    with open(path(state_dir, key, PID), "w", encoding="utf-8") as handle:
        handle.write(str(pid))


def stopped(state_dir: str, key: str) -> str:
    """Why the start of ticket `key` is over, "" while its process runs or when none was kept: "its start stopped
    after <last step>" and, when it printed one, ": <its last error line>"."""
    try:
        with open(path(state_dir, key, PID), encoding="utf-8") as handle:
            pid = int(handle.read().strip())
        if alive.alive_pid(pid) is not False:
            return ""
        with open(path(state_dir, key, LOG), encoding="utf-8", errors="replace") as handle:
            lines = [line.strip() for line in handle if line.strip()]
    except (OSError, ValueError):
        return ""
    steps = [line[len(STEP):] for line in lines if line.startswith(STEP)]
    errors = [line for line in lines if not line.startswith(STEP)]
    why = f"its start stopped after {steps[-1]}" if steps else "its start stopped before its first step"
    return f"{why}: {errors[-1][:160]}" if errors else why
