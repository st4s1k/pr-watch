"""The memory folder Claude Code gives a session: <its config folder>/projects/<the folder it started in>/memory, the
folder Claude Code's own prompt tells it to keep its memory in. Claude Code names the project folder after the start
folder's real path, each sign but a letter or a digit a `-`; a name over 200 signs it shortens with a hash, which is
not known here: such a session gets none."""
from __future__ import annotations

import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

LONGEST = 200                                          # Claude Code's longest project name before it adds a hash


def folder(start: str) -> str:
    """The memory folder of a session started in `start`; "" when its name is not known."""
    name = re.sub(r"[^A-Za-z0-9]", "-", os.path.realpath(start))
    if len(name) > LONGEST:
        return ""
    config = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")
    return os.path.join(config, "projects", name, "memory")
