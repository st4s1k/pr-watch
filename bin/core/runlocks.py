"""What runs now, told by lock files in the state folder (core/files.py's held() and taken()).

A watcher check holds CHECK (.pr-watchd.lock) while it checks (bin/pr-watchd.py). An update holds UPDATE
(.update.lock) while it installs, and CHECK too while it swaps the code (bin/updates/): the swap waits for the
running check, and no check starts mid-swap, so no check runs on files swapped under it (a module the release
removed or renamed would be gone at its next import).
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

CHECK = ".pr-watchd.lock"
UPDATE = ".update.lock"
SWAP_WAIT = float(os.environ.get("PR_WATCH_SWAP_WAIT") or 300)   # s an update's swap waits for a running check


def held(state_dir: str, name: str, wait: float = 0):
    """`with held(state_dir, CHECK) as mine:` holds that lock while the block runs (files.held)."""
    return files.held(os.path.join(state_dir, name), wait)


def taken(state_dir, name):
    """True while that lock is held: a check, or an update, runs."""
    return files.taken(os.path.join(state_dir, name))
