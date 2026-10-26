"""What a release changes: job files or the app's. Job files are what a running job (a background session's pass, a
review run by hand) runs or reads: JOB_PATHS (the scripts, the skills, the hooks a session is given, the LaunchAgent);
the rest of a release is the app's: APP_PATHS (the app, the dashboard's pages, the docs). An update that changes no
job file installs also while jobs run: the dashboard reads the sessions again from their own files. One that
changes job files waits while a job runs, or, pressed, installs and keeps the version the jobs started on
(bin/jobfiles.py, the sessions' links)."""
from __future__ import annotations

import hashlib
import os
import sys
from typing import Dict, Iterable, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.installed import NOT_IN_COPY  # noqa: E402

JOB_PATHS = ("bin/", "skills/", "launchd/")
APP_PATHS = ("dashboard/", "presets/", "app/", "rust/", "docs/", "tests/", ".github/", ".claude-plugin/", ".gitignore",
             "ARCHITECTURE.md", "AGENTS.md", "CHANGELOG.md", "CLAUDE.md", "DECISIONS.md", "README.md", "WORK.md", "Install PR Watch.command",
             "config.example.json", "install.sh", "uninstall.sh", "support.json",
             "VERSION", "UPSTREAM", "skills.sha256")       # the last three: written into the app by bin/build-app.sh
NOT_SHIPPED = ("tests/", "dev/", "plugins/", ".github/", "AGENTS.md", "ARCHITECTURE.md", "CLAUDE.md", "DECISIONS.md",
               "WORK.md")      # in git, never what a user runs or reads: a change to only these cuts no release (dev/runner/ts/release.ts)
WORDS = {"jobs": "review machinery (bin/, skills/)", "app": "app"}   # what a release changes, as the dialog says it


def _named(path: str, paths: Iterable[str]) -> bool:
    """Whether a list names the path: the same file, or a folder (ending in "/") it is under."""
    return any(path == known or known.endswith("/") and path.startswith(known) for known in paths)


def group(path: str) -> Optional[str]:
    """"jobs" or "app" for a path of a release (relative, "/" between folders); None for one neither list names."""
    found = [name for name, paths in (("jobs", JOB_PATHS), ("app", APP_PATHS)) if _named(path, paths)]
    return found[0] if len(found) == 1 else None


def shipped(path: str) -> bool:
    """Whether a user gets the path in a release: a path of a release's lists that is not in NOT_SHIPPED."""
    return group(path) is not None and not _named(path, NOT_SHIPPED)


def groups(paths: Iterable[str]) -> List[str]:
    """What the changed `paths` touch, ["jobs", "app"] or part of it; a path no list names counts as a job's."""
    touched = {group(path) or "jobs" for path in paths}
    return [name for name in WORDS if name in touched]


def hashes(root: str) -> Dict[str, str]:
    """{relative path: SHA-256} of the files under a copy of pr-watch."""
    found = {}
    for folder, folders, names in os.walk(root):
        folders[:] = [name for name in folders if name not in NOT_IN_COPY]
        for name in names:
            if name in NOT_IN_COPY:
                continue
            path = os.path.join(folder, name)
            with open(path, "rb") as source:
                found[os.path.relpath(path, root).replace(os.sep, "/")] = hashlib.sha256(source.read()).hexdigest()
    return found


def changed(old_root: str, new_root: str) -> List[str]:
    """The paths that differ between two copies of pr-watch (changed, added or gone), sorted."""
    old, new = hashes(old_root), hashes(new_root)
    return sorted(path for path in old.keys() | new.keys() if old.get(path) != new.get(path))
