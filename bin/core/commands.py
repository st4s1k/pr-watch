"""Another program's command (launchctl, ps, open, codesign, …), run so that it never raises for the program itself:
its exit says what happened. gh has its own adapter (core/github.py). A test patches outside() here, or prwatch.outside
for prwatch's own callers."""
from __future__ import annotations

import os
import subprocess
import sys
from typing import Any, Sequence

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed


def outside(command: Sequence[str], timeout: float = 60, **options: Any) -> subprocess.CompletedProcess:
    """Runs a command of another program and returns its finished process. Never raises for the program itself: one
    that is not there answers exit 127, one that runs past `timeout` s is stopped and answers exit 124, each with its
    reason in stderr, so a caller that reads the exit code goes on."""
    options = dict({"capture_output": True, "text": True}, **options)
    try:
        return subprocess.run(command, timeout=timeout, **options)
    except subprocess.TimeoutExpired:
        why = f"{os.path.basename(str(command[0]))}: no answer in {round(timeout)} s"
        return subprocess.CompletedProcess(command, 124, "" if options.get("text") else b"",
                                           why if options.get("text") else why.encode())
    except OSError as failure:                         # not installed, not runnable
        why = f"{os.path.basename(str(command[0]))}: {failure.strerror or failure}"
        return subprocess.CompletedProcess(command, 127, "" if options.get("text") else b"",
                                           why if options.get("text") else why.encode())
