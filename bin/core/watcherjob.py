"""The LaunchAgents of pr-watch watchers: where they are (agents_dir), what a plist runs (job_of), whether one
is loaded."""
from __future__ import annotations

import os
import plistlib
import subprocess
import sys
from typing import Any, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.installed import app_of  # noqa: E402


def agents_dir() -> str:
    return os.path.join(os.path.expanduser("~"), "Library", "LaunchAgents")


def job_of(plist: str) -> Optional[Dict[str, Any]]:
    """What a pr-watch LaunchAgent plist runs: {label, repoDir, where (the app, or the folder), config},
    or None (no such file, or not a pr-watch watcher)."""
    try:
        with open(plist, "rb") as source:
            job = plistlib.load(source)
        script = str(job["ProgramArguments"][-1])
    except (OSError, ValueError, KeyError, IndexError, TypeError, AttributeError, plistlib.InvalidFileException):
        return None
    if not script.endswith("/bin/pr-watchd.py"):
        return None
    folder = os.path.dirname(os.path.dirname(script))
    return {"label": job.get("Label"), "repoDir": folder, "where": app_of(folder) or folder,
            "config": (job.get("EnvironmentVariables") or {}).get("PR_WATCH_CONFIG")}


def loaded(label: str) -> bool:
    """True when launchd has the job `label` loaded (PR_WATCH_LAUNCHCTL names another launchctl: the tests')."""
    command = os.environ.get("PR_WATCH_LAUNCHCTL") or "launchctl"
    try:
        return subprocess.run([command, "print", f"gui/{os.getuid()}/{label}"], capture_output=True,
                              timeout=30).returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False
