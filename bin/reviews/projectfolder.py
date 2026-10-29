"""The folder Claude Code keeps a background pass's own files in: <CLAUDE_CONFIG_DIR, else ~/.claude>/projects/<its
folder's path, each character but a letter or digit made a "-">. Claude Code saves a long output there, in
<session>/tool-results/, and the pass then greps it; don't-ask mode refuses a read outside the pass's folders, so this is one of them. Read only:
no write rule names it."""
from __future__ import annotations

import os
import re
from typing import List


def flags(where: str) -> List[str]:
    """["--add-dir", folder] for the pass that runs in `where`; the folder is made first (Claude Code makes it only at
    its first save)."""
    claude = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")
    folder = os.path.join(claude, "projects", re.sub("[^A-Za-z0-9]", "-", os.path.realpath(where)))
    os.makedirs(folder, exist_ok=True)
    return ["--add-dir", folder]
