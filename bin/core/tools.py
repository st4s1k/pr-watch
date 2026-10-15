"""Where tmux and Claude Code are on this Mac: $PR_WATCH_TMUX / $PR_WATCH_CLAUDE when set (a test's stand-in), else the
one on PATH, else Homebrew's places and ~/.local/bin, where Claude Code's installer puts it (a launchd PATH lacks
them)."""
from __future__ import annotations

import os
import shutil
import sys
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

DIRS = ("/opt/homebrew/bin", "/usr/local/bin", os.path.join(os.path.expanduser("~"), ".local", "bin"))


def find(name: str) -> Optional[str]:
    """The path of `name` ("tmux" or "claude"), or None when it is not installed."""
    given = os.environ.get(f"PR_WATCH_{name.upper()}")
    if given:
        return given if os.access(given, os.X_OK) else None
    found = shutil.which(name)
    if found:
        return found
    return next((os.path.join(folder, name) for folder in DIRS if os.access(os.path.join(folder, name), os.X_OK)),
                None)
