"""Where this copy of PR Watch is: its folder (REPO_DIR, the one above bin/) and the desktop app it sits in (APP:
<app>/Contents/Resources/pr-watch; None for a git checkout). The app is swapped whole by an update; a checkout is
fast-forwarded. Plain values, read once. Its config.json and state come from core/home.py."""
from __future__ import annotations

import os
import sys
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

REPO_DIR = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
APP_PART = os.path.join("Contents", "Resources", "pr-watch")
NOT_IN_COPY = (".DS_Store", "__pycache__", ".git")    # never part of a copy of pr-watch: not compared, not kept


def app_of(folder: str) -> Optional[str]:
    """The .app this copy of pr-watch sits in (<app>/Contents/Resources/pr-watch), or None: a git checkout."""
    app, _, rest = folder.rpartition(os.sep + APP_PART)
    return app if app.endswith(".app") and not rest else None


APP = app_of(REPO_DIR)
