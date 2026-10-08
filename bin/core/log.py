"""The log: one line per entry in a log of the state folder (actions.log by default)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402


def one_line(text, limit=300):
    """An error text on one line (gh prints hints on extra lines; a log keeps one line per entry).
    limit None: the whole text."""
    return " ".join(str(text).split())[:limit]


def log_action(state_dir, line, name="actions.log"):
    """One line in <state_dir>/actions.log (or `name`). Never raises: the folder may be gone (uninstall --purge)."""
    try:
        with open(os.path.join(state_dir, name), "a") as log:
            log.write(f"{clock.now()} {one_line(line, 1000)}\n")
    except OSError:
        pass
