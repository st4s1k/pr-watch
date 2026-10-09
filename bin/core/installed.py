"""Where this copy of PR Watch is: its folder (REPO_DIR, the one above bin/), the desktop app it sits in (APP:
<app>/Contents/Resources/pr-watch; None for a git checkout), and the app's own folder (APP_SUPPORT), which keeps its
config.json and state. The app is swapped whole by an update; a checkout is fast-forwarded. Plain values, read once:
a test names its config with PR_WATCH_CONFIG instead."""
from __future__ import annotations

import os
import sys
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

REPO_DIR = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
APP_PART = os.path.join("Contents", "Resources", "pr-watch")
APP_SUPPORT = os.path.join(os.path.expanduser("~"), "Library", "Application Support", "PR Watch")
NOT_IN_COPY = (".DS_Store", "__pycache__", ".git")    # never part of a copy of pr-watch: not compared, not kept


def app_of(folder: str) -> Optional[str]:
    """The .app this copy of pr-watch sits in (<app>/Contents/Resources/pr-watch), or None: a git checkout."""
    app, _, rest = folder.rpartition(os.sep + APP_PART)
    return app if app.endswith(".app") and not rest else None


APP = app_of(REPO_DIR)
