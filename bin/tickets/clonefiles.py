"""The file names in PR Watch's own clone of a watched repo at origin's main (<state_dir>/checkouts/<name>, core/git.py's
clone_folder()), for pick.py's clue of a file the ticket's title names. The clone as it is: no fetch and no clone made
at Start (each pass fetches it); a repo with no clone, or a git that fails, has None: no clue there."""
from __future__ import annotations

import os
import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402

MAIN = "origin/HEAD"                                   # origin's default branch, where the session's worktree starts
TIMEOUT = 30                                           # s: the tree alone, no file contents (a partial clone has none)


def names(state_dir: str, repo_name: str) -> set | None:
    """The base names of the clone's files at origin's main ({"FooTest.java", "README.md"}), None with no clone or a
    git that fails."""
    where = git.clone_folder(state_dir, repo_name)
    if not os.path.exists(os.path.join(where, ".git")):
        return None
    code, listed, _ = git.run(where, "ls-tree", "-r", "-z", "--name-only", MAIN, timeout=TIMEOUT)
    return {os.path.basename(path) for path in listed.split("\0") if path} if code == 0 else None


def lister(state_dir: str) -> Callable[[str], set | None]:
    """names() in one state folder, by repo name: pick.pick()'s `files`."""
    return lambda repo_name: names(state_dir, repo_name)
