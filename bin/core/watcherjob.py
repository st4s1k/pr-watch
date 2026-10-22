"""The LaunchAgents of pr-watch watchers: what a plist runs (job_of), and which loaded one writes a state folder."""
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
    """What a pr-watch LaunchAgent plist runs: {label, repoDir, where (the app, or the folder), config, stateDir},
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
    out = job.get("StandardOutPath")
    return {"label": job.get("Label"), "repoDir": folder, "where": app_of(folder) or folder,
            "config": (job.get("EnvironmentVariables") or {}).get("PR_WATCH_CONFIG"),
            "stateDir": os.path.dirname(out) if out else None}


def _loaded(label: str) -> bool:
    command = os.environ.get("PR_WATCH_LAUNCHCTL") or "launchctl"
    try:
        return subprocess.run([command, "print", f"gui/{os.getuid()}/{label}"], capture_output=True,
                              timeout=30).returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False


def loaded_job_writing(state_dir: str, own_label: Optional[str]) -> Optional[Dict[str, Any]]:
    """The loaded watcher job (job_of) that writes `state_dir` and names a config, or None. When `own_label`'s own
    plist is there, the copy asking has a watcher of its own: None, its own config is the one."""
    folder = agents_dir()
    if own_label and os.path.exists(os.path.join(folder, own_label + ".plist")):
        return None
    try:
        names = sorted(name for name in os.listdir(folder) if name.endswith(".plist"))
    except OSError:
        return None
    here = os.path.realpath(os.path.expanduser(state_dir))
    for name in names:
        job = job_of(os.path.join(folder, name))
        if job and job["config"] and job["stateDir"] and os.path.realpath(job["stateDir"]) == here \
                and os.path.isfile(os.path.expanduser(job["config"])) and _loaded(job["label"] or name[:-6]):
            return job
    return None
