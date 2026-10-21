"""The log: one line per entry in a log of the state folder (actions.log by default)."""
from __future__ import annotations

import os
import sys
from typing import Any, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402

SETTINGS_LOG = "settings.log"                          # one line per save of config.json that changed something, and
                                                       # per other change of this install: a team preset, an import,
                                                       # the watcher moved here (prwatch.SETTINGS_LINES), a PR's
                                                       # Auto-fix


def one_line(text: Any, limit: Optional[int] = 300) -> str:
    """An error text on one line (gh prints hints on extra lines; a log keeps one line per entry).
    limit None: the whole text."""
    return " ".join(str(text).split())[:limit]


def short_line(text: Any, limit: int) -> str:
    """`text` on one line, cut at a word with "…" when it is longer than `limit` (the "…" counts)."""
    line = one_line(text, None)
    if len(line) <= limit:
        return line
    cut = line[:limit - 1]
    return (cut.rsplit(" ", 1)[0] if " " in cut else cut) + "…"


def log_action(state_dir, line, name="actions.log"):
    """One line in <state_dir>/actions.log (or `name`). Never raises: the folder may be gone (uninstall --purge)."""
    try:
        with open(os.path.join(state_dir, name), "a") as log:
            log.write(f"{clock.now()} {one_line(line, 1000)}\n")
    except OSError:
        pass
