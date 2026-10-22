"""The PATH of the user's login shell, so a session finds a tool the watcher's own PATH lacks (docker in
/usr/local/bin, a version manager's shims). Read once; empty when the shell does not answer in time."""
from __future__ import annotations

import functools
import os
import subprocess
import sys
from typing import List

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

WAIT = 5                                               # seconds the shell has to answer


@functools.lru_cache(maxsize=None)
def _asked(shell: str) -> str:
    try:
        done = subprocess.run([shell, "-l", "-c", 'printf %s "$PATH"'], capture_output=True, text=True,
                              timeout=WAIT, stdin=subprocess.DEVNULL)
    except (OSError, subprocess.SubprocessError):
        return ""
    return done.stdout.strip() if done.returncode == 0 else ""


def folders() -> List[str]:
    """The login shell's PATH folders ($SHELL, else zsh), [] when it cannot be read."""
    return [folder for folder in _asked(os.environ.get("SHELL") or "/bin/zsh").split(":") if folder]
