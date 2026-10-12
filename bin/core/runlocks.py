"""What runs now, told by lock files in the state folder (core/files.py's held() and taken()).

A watcher check holds CHECK (.pr-watchd.lock) while it checks (bin/pr-watchd.py). An update holds UPDATE
(.update.lock) while it installs, and CHECK too while it swaps the code (bin/updates/): the swap waits for the
running check, and no check starts mid-swap, so no check runs on files swapped under it (a module the release
removed or renamed would be gone at its next import). ours() says whether this process holds one: the tidy-up of
PR Watch's clones runs only under the check's lock (bin/clonetidy.py).
"""
import contextlib
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

CHECK = ".pr-watchd.lock"
UPDATE = ".update.lock"
SWAP_WAIT = float(os.environ.get("PR_WATCH_SWAP_WAIT") or 300)   # s an update's swap waits for a running check
OURS = set()                                           # the locks this process holds now (ours())


@contextlib.contextmanager
def held(state_dir: str, name: str, wait: float = 0):
    """`with held(state_dir, CHECK) as mine:` holds that lock while the block runs (files.held)."""
    with files.held(os.path.join(state_dir, name), wait) as mine:
        if mine:
            OURS.add(name)
        try:
            yield mine
        finally:
            if mine:
                OURS.discard(name)


def ours(name: str) -> bool:
    """True while this process holds that lock (held(), in any of its threads): for CHECK, no check runs in another
    process meanwhile."""
    return name in OURS


def taken(state_dir, name):
    """True while that lock is held: a check, or an update, runs."""
    return files.taken(os.path.join(state_dir, name))
